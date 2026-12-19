use super::*;

impl Parser {
    // -- expressions -----------------------------------------------------------------

    /// An expression, with v2's operators and v2's precedence.
    pub(super) fn parse_expression(&mut self) -> Result<Node, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_expression_inner())
    }

    pub(super) fn parse_expression_inner(&mut self) -> Result<Node, SyntaxError> {
        // The bracket that the end of the line does not close: the v1 reads
        // the line that comes as a line of its own, and the value that is
        // asked for here is not there.
        if let Some(refusal) = self.the_refusal_of_the_bracket_that_the_line_does_not_close() {
            return Err(refusal);
        }
        self.parse_binary(precedence::COMMA)
    }

    /// The binary operators, from the loosest to the tightest.
    ///
    /// The precedence is a number and the parser compares the numbers: a
    /// bigger number binds tighter, and the operator that comes after the
    /// one being parsed says how far to the right the expression reaches.
    /// A right-associative operator reaches as far as it can; a
    /// left-associative one stops before the next of its own kind.
    pub(super) fn parse_binary(&mut self, min: u8) -> Result<Node, SyntaxError> {
        self.with_recursion_depth(|this| {
            let left = this.parse_unary()?;
            this.parse_binary_after(left, min)
        })
    }

    /// The binary operators that come after the value that was read.
    ///
    /// Measured on the binary of v2.0.19: the expression of
    /// a statement may begin with a value that is already read -- the call
    /// of a statement, for instance -- and the operators that follow it
    /// are a part of it.
    /// Whether a mark that no expression follows comes after the value that
    /// was just read.
    ///
    /// Measured on the binary of v2.0.33: the mark that follows the operand
    /// of a reference is refused before the reference is, so the rule of the
    /// reference has to know whether such a mark is there.
    pub(super) fn a_mark_without_an_expression_follows(&self) -> bool {
        self.at_op(&["?"]) && !self.an_expression_follows_the_question()
    }

    /// Whether an expression begins after the operator that is here.
    ///
    /// Measured on the binary of v2.0.19: the `?` of a ternary
    /// is followed by the value of the arm that is taken, and the `?` of the
    /// absent value is followed by the end of the expression -- a bracket, a
    /// comma, a colon or the end of the line.
    pub(super) fn an_expression_follows_the_question(&self) -> bool {
        let mut at = self.position + 1;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        match self.tokens.get(at) {
            None => false,
            Some(token) => {
                if token.kind == TokenKind::Eof {
                    return false;
                }
                if token.kind == TokenKind::Op {
                    // Measured on the test suite of KeySharp (the corpus
                    // script `assign-unset.ahk`) and on the notes of
                    // v2.1-alpha: the percent sign that closes a name the
                    // script builds is not an expression, so the `?` glued
                    // before it is the mark of the name that may be absent
                    // and not the question of a ternary. A percent that is
                    // spaced opens a deref, and the question is the ternary
                    // one: the `1 ? %v% : 0` of the v1.
                    if token.value == "%" {
                        return !self.dialect.policy().parser.the_chain_may_be_skipped || self.peek().spaced;
                    }
                    if matches!(token.value.as_str(), ")" | "]" | "}" | "," | ":" | "?")
                        || (self.dialect.policy().parser.the_chain_may_be_skipped && token.value == "??")
                    {
                        return false;
                    }
                }
                true
            }
        }
    }

    /// The refusal of the mark `?` that follows an expression and that has no
    /// expression after it.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the mark is
    /// the `?` that no expression follows, and it is not taken by every
    /// expression. The operand it binds to is the last operand of the
    /// expression that is written before it -- the mark of `y + z?` is the
    /// mark of `z`, and the mark of `y ? 1 : z?` is the mark of `z` -- and a
    /// parenthesis around that operand makes it a value: `(y)?` is refused and
    /// `(y?)` is not.
    ///
    /// The v2.0.33 takes the mark of the name of a variable alone, and only
    /// where a bracket, a brace, a comma or a colon follows it: the `x := y?`
    /// that ends a line is the ternary whose operand is missing. Everything
    /// else is refused with "Syntax error." when a bracket, a brace, a comma
    /// or a colon follows, and with "Missing operand." when the line ends --
    /// the `x := 1?` is the second and the `f(1?)` is the first.
    ///
    /// The v2.1-alpha.39 takes the mark of every expression that may have no
    /// value, wherever the mark is written, and refuses the rest with
    /// `Unexpected "?"`. The keyword `unset` may come from a parenthesis
    /// there -- `(unset)?` is taken and `(y)?` is not.
    ///
    /// The v1 has no such refusal: the mark of the v1 is read the way it was
    /// read before.
    pub(super) fn the_refusal_of_the_mark(&mut self, left: &Node) -> Option<SyntaxError> {
        if self.dialect.is_the_v1() {
            return None;
        }
        let at = self.position;
        let token = self.tokens.get(at)?;
        // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: a brace
        // that follows the mark is not a bracket that the mark takes. The
        // reference goes on looking for the operand of the `?` and refuses
        // the brace: the `x := y? }` and the `x := 1? }` of a function whose
        // brace closes on the line of the statement are both refused with
        // `Unexpected "}"` and the statement that holds the mark.
        //
        // The brace that comes on the line after the line of the mark is
        // refused the same way, and the text that is named is the statement
        // and the brace: the `x := y?` of a line and the `}` of the line that
        // follows it are `Unexpected "}"` and `x := y? }`. The mark of a
        // reference is refused the same way, where the reference of the v2.1
        // would say that the `&` requires a variable, and the mark of a value
        // is refused the same way, where the v2.1 would say `Unexpected "?"`.
        let mut after_the_mark = at + 1;
        while self
            .tokens
            .get(after_the_mark)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            after_the_mark += 1;
        }
        if self.expected_bracket != Some("}")
            && self
                .tokens
                .get(after_the_mark)
                .is_some_and(|token| token.kind == TokenKind::Op && token.value == "}")
        {
            let text = format!(
                "{} }}",
                the_source_of_a_definition(self, self.statement_start.min(at), at + 1)
            );
            return Some(SyntaxError {
                message: self.the_message_of_a_bracket("Unexpected \"}\"", &text),
                line: token.line,
                column: token.column,
            });
        }
        let mark_next = if self.expected_bracket.is_some() {
            self.tokens.get(after_the_mark)
        } else {
            self.tokens.get(at + 1)
        };
        let a_bracket_follows = matches!(
            mark_next,
            Some(after)
                if after.kind == TokenKind::Op
                    && (matches!(after.value.as_str(), ")" | "]" | "," | ":")
                        || (self.expected_bracket == Some("}") && after.value == "}"))
        );
        let from_a_group = self.the_operand_of_the_mark_came_from_a_group(at);
        // Measured on the binary of v2.1-alpha.39: the reference operator
        // needs a variable, and the mark makes the operand of the `&` one
        // that is not a variable: `IsSet(&y?)`, `f(&y?)`, `a[&y?]`,
        // `x := [&y?, 1]`, `IsSet(&%y%?)` and `IsSet(&o.p?)` are refused
        // with `"&" requires a variable.` and no text, and `x := &y?` at the
        // end of a line is refused the same way. A parenthesis around the
        // reference makes it a value, and the mark of a value is refused
        // with `Unexpected "?"`: `IsSet((&y)?)` and `IsSet(&(y)?)`.
        //
        // The v2.0.33 takes the mark of `&y` the way it takes the mark of
        // `y` -- `a[&y?]` and `x := [&y?, 1]` load -- and refuses the mark of
        // `&o.p` with "Syntax error.".
        if self.dialect.policy().parser.the_chain_may_be_skipped
            && !from_a_group
            && the_operand_of_the_mark_is_a_reference(left)
        {
            return Some(SyntaxError {
                message: "\"&\" requires a variable.".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        let operand = the_operand_of_the_mark(left);
        // Measured on the binary of v2.0.33: the mark takes the name of a
        // variable only when that name is the whole expression that is written
        // before it. A variable that is an operand of an operator is refused at
        // the load with "Syntax error." and no text -- `f(y + z?)`,
        // `g(y + z?)`, `g(y * z?)`, `g(y . z?)`, `g(y + z ?)`, `g(-y?)`,
        // `g(!y?)`, `g(y ? 1 : z + w?)`, `x := [y + z?, 1]`, `x := (y + z?)`
        // and `a[y + z?]` -- and the refusal comes before the arity of the
        // call. The v2.1-alpha.39 takes the mark of every expression that may
        // have no value, whatever is written before it.
        //
        // A bracket has to follow the mark: the `x := y + z?` that ends the
        // file is the operand that is not there, and the brace that closes a
        // function is refused above. The refusal waits for the statement that
        // holds it to be read, so the refusals of the parse come first: the
        // `:` that the `g(y? + z?)` misses, and the words of `IsSet` of the
        // `IsSet(y + z?)`, the `IsSet(g(y + z?))` and the `IsSet(-y?)`.
        //
        // A reference is not an operand of an operator here: the v2.0.33 takes
        // the mark of `&y` the way it takes the mark of `y`, and the
        // `a[&y?]` and the `x := [&y?, 1]` load.
        if !self.dialect.policy().parser.the_chain_may_be_skipped
            && a_bracket_follows
            && !from_a_group
            && the_operand_of_the_mark_is_a_variable(operand)
            && !the_operand_of_the_mark_is_a_reference(left)
            && the_operand_of_the_mark_came_from_an_operator(left)
            && self.the_refusal_of_the_mark_of_an_operand.is_none()
        {
            self.the_refusal_of_the_mark_of_an_operand = Some(SyntaxError {
                message: "Syntax error.".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        let taken = if self.dialect.policy().parser.the_chain_may_be_skipped {
            if from_a_group {
                the_grouped_inner_may_carry_a_mark(operand)
            } else {
                the_operand_of_the_mark_may_be_unset(operand)
            }
        } else {
            a_bracket_follows
                && !from_a_group
                && the_operand_of_the_mark_is_a_variable(operand)
        };
        if taken {
            return None;
        }
        let reason = if self.dialect.policy().parser.the_chain_may_be_skipped {
            "Unexpected \"?\""
        } else if a_bracket_follows {
            "Syntax error."
        } else {
            "Missing operand."
        };
        Some(SyntaxError {
            message: format!(
                "{reason}\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at)
            ),
            line: token.line,
            column: token.column,
        })
    }

    /// Whether the operand of the mark came from a parenthesis.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: a
    /// parenthesis around the operand makes it a value that the mark does not
    /// take -- `(y)?`, `(h.Prop)?` and `(f())?` are refused, and `f()?`,
    /// `y(z)?` and `(y)(z)?` are not. The last token of the operand is the
    /// token that comes before the `?`, and the parenthesis that opens it is
    /// the one that the depth of the tokens finds.
    ///
    /// The list of the arguments of a call is glued to the value it calls: a
    /// name, a number, a text, a parenthesis, a bracket, a brace or the percent
    /// sign that closes a name the script builds. A word the language reserves
    /// is not a value -- the `not(y)` is the `not` of the group -- and a
    /// parenthesis with a space before it is a group: the `y (z)?` is refused
    /// and the `y(z)?` is not.
    pub(super) fn the_operand_of_the_mark_came_from_a_group(&self, at: usize) -> bool {
        let Some(closing) = at.checked_sub(1).and_then(|index| self.tokens.get(index)) else {
            return false;
        };
        if closing.kind != TokenKind::Op || closing.value != ")" {
            return false;
        }
        let mut depth = 0usize;
        let mut index = at - 1;
        let open = loop {
            let Some(token) = self.tokens.get(index) else {
                return false;
            };
            if token.kind == TokenKind::Op {
                if token.value == ")" {
                    depth += 1;
                } else if token.value == "(" {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break index;
                    }
                }
            }
            if index == 0 {
                return false;
            }
            index -= 1;
        };
        let opening = &self.tokens[open];
        let before = open.checked_sub(1).map(|index| &self.tokens[index]);
        let the_list_of_a_call = !opening.spaced
            && before.is_some_and(|token| match token.kind {
                TokenKind::Name
                | TokenKind::Number
                | TokenKind::String
                | TokenKind::UnclosedText => true,
                TokenKind::Op => matches!(token.value.as_str(), ")" | "]" | "}" | "%"),
                _ => false,
            });
        !the_list_of_a_call
    }

    pub(super) fn parse_binary_after(&mut self, mut left: Node, min: u8) -> Result<Node, SyntaxError> {
        loop {
            // A line that begins with an operator continues the expression
            // of the one above, the way the v2 reads it.
            if self.peek().kind == TokenKind::Newline
                && (self.the_next_line_begins_with_a_binary_operator()
                    || (self.dialect.is_the_v1()
                        && !self.the_next_line_begins_with_a_comma()
                        && self.the_next_line_is_a_continuation_line_of_the_v1(self.position)))
            {
                self.skip_newlines();
                if self.dialect.policy().parser.the_chain_may_be_skipped
                    && self.at_op(&["?"])
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|tok| tok.kind == TokenKind::Op && tok.value == "." && !tok.spaced)
                {
                    left = self.parse_suffixes(left, true, false)?;
                    continue;
                }
            }
            // The ternary is not in the table: it takes two expressions
            // and a colon, and the colon belongs to it.
            if self.at_op(&["?"]) && precedence::TERNARY >= min {
                // Measured on v1.1.37.02 (`path ?: path=%A_ScriptDir%`):
                // when `?` is immediately followed by `:` in v1, it is a
                // ternary with an empty then-branch rather than `Maybe`.
                let empty_then_ternary = self.dialect.is_the_v1()
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|next| next.kind == TokenKind::Op && next.value == ":");
                // Measured on the binary of v2.0.19: the `?`
                // that has no expression after it marks the value that may be
                // absent -- `x := (v?)` is the value of `v` when it has one and
                // the absent value when it has none -- and it is not the
                // ternary.
                if !empty_then_ternary && !self.an_expression_follows_the_question() {
                    // Measured on the binaries of v2.0.33 and of
                    // v2.1-alpha.39: the mark is not taken by every
                    // expression, and the dialect that does not take it
                    // refuses the script at the load.
                    if let Some(refusal) = self.the_refusal_of_the_mark(&left) {
                        return Err(refusal);
                    }
                    let line = left.line();
                    self.next();
                    left = Node::Maybe {
                        value: Box::new(left),
                        // The value of the name that may be absent is the name:
                        // a parenthesis after it is what makes it a group.
                        from_a_group: false,
                        line,
                    };
                    continue;
                }
                let at = self.position;
                let token = self.next();
                // Measured on the binary of v2.1-alpha.39: the arm of the then
                // may be on the line that follows the `?` when a bracket is
                // open -- the `x := (1 ?\n 2 : 3)` is one expression. The v1
                // does not take the newlines of a bracket.
                if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
                    self.skip_newlines();
                }
                // Measured on the binary of v2.1-alpha.39: the arm of the then
                // may be on the line that follows the `?` when a bracket is
                // open -- the `x := (1 ?\n 2 : 3)` is one expression. The v1
                // does not take the newlines of a bracket.
                if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
                    self.skip_newlines();
                }
                // Measured on the binaries of v1.1.37.02 and v2.0.19: the arm
                // of the then may hold a ternary of its own without
                // parentheses: the `a ? b ? c : d : e` is the `a ? (b ? c : d) : e`.
                let then = if empty_then_ternary {
                    Node::Literal {
                        value: LiteralValue::Text("".into()),
                        line: token.line,
                    }
                } else {
                    self.parse_binary(precedence::TERNARY)?
                };
                // Measured on the binary of v2.0.19: the line
                // that begins with the colon of the other arm continues the
                // line above, so the colon may be on the line that comes.
                if self.peek().kind == TokenKind::Newline {
                    let mut at = self.position;
                    while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
                        at += 1;
                    }
                    let the_colon_is_there = self
                        .tokens
                        .get(at)
                        .map(|token| token.kind == TokenKind::Op && token.value == ":")
                        .unwrap_or(false);
                    if the_colon_is_there {
                        self.skip_newlines();
                    }
                }
                // Measured on the binary of v1.1.37.02: the ternary that has no
                // colon answers the empty text: the `x := 1 ? "a"` and
                // `x := (a ? b)` leave the expression empty, and the load
                // accepts it (even inside `(...)` where `expect_op(":")`
                // would otherwise report `Missing ")"`).
                if self.dialect.is_the_v1() && !self.at_op(&[":"]) {
                    left = Node::Ternary {
                        condition: Box::new(left),
                        then: Box::new(Node::Literal {
                            value: LiteralValue::Text("".into()),
                            line: token.line,
                        }),
                        otherwise: Box::new(Node::Literal {
                            value: LiteralValue::Text("".into()),
                            line: token.line,
                        }),
                        line: token.line,
                    };
                    continue;
                }
                // Measured on the binary of v2.0.19: the
                // question that has no colon says so, and the text that is
                // named begins at the question mark.
                if let Err(error) = self.expect_op(":") {
                    if !error.message.starts_with("Missing \":\"") {
                        return Err(error);
                    }
                    // Measured on the binary of v2.1-alpha.39: the dialect
                    // that takes the mark of what may have no value says
                    // `Unexpected "?"` where the v2.0.33 says that the `?` is
                    // missing its `:`. The text that is named is the same: the
                    // rest of the line from the question mark.
                    let reason = if self.dialect.policy().parser.the_chain_may_be_skipped {
                        "Unexpected \"?\""
                    } else {
                        "A \"?\" is missing its \":\""
                    };
                    return Err(SyntaxError {
                        message: format!(
                            "{reason}\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, at)
                        ),
                        line: token.line,
                        column: token.column,
                    });
                }
                // Measured on the binary of v2.1-alpha.39: the other arm may be
                // on the line that follows the `:` as well, when a bracket is
                // open -- the `x := (1 ? 2 :\n 3)` is one expression.
                if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
                    self.skip_newlines();
                }
                let otherwise = if self.dialect.is_the_v1()
                    && (self.at_op(&[",", ")", "]", "}"]) || self.at_end_of_statement())
                {
                    Node::Literal {
                        value: LiteralValue::Text("".into()),
                        line: token.line,
                    }
                } else {
                    self.parse_binary(precedence::TERNARY)?
                };
                left = Node::Ternary {
                    condition: Box::new(left),
                    then: Box::new(then),
                    otherwise: Box::new(otherwise),
                    line: token.line,
                };
                continue;
            }
            let Some((op, prec, right_associative)) = self.peek_binary_op() else {
                // Measured on the binary of AutoHotkey v1.1.37.02 on
                // 2026-11-27: the point of a member that reaches into nothing
                // is a complaint of its own, and the text that it names is
                // the rest of the line, from the point: the `x := a. + 1` is
                // refused with "Ambiguous or invalid use of "."." and the
                // point and the operator that comes after it.
                //
                // The dot that has a space before it is the operator of the
                // concat of the v2, and the v1 loads it: the `x := a . b` is
                // a script that loads.
                if self.at_op(&["."]) && self.the_space_after_is_there() {
                    if let Some(refusal) = self.dialect.the_refusal_of_the_point_of_an_operand(
                        &the_source_of_the_rest_of_the_line(self, self.position),
                    ) {
                        return Err(self.error(refusal));
                    }
                    // Measured on the binary of v2.0.19: the dot
                    // that does not reach into a value is a "Syntax error." and
                    // the rest of the line, from the dot.
                    return Err(self.error(format!(
                        "Syntax error.\n     Specifically: {}",
                        the_source_of_the_rest_of_the_line(self, self.position)
                    )));
                }
                // Measured on the binary of the v2.0.33: inside a bracket the
                // newline is not the end of the expression: the values of the
                // line that follows are a part of it. The `f("a"` of one line
                // and the `"b")` of the next is one argument, "ab", and the
                // tree refused it with "Missing ")"".
                //
                // The literal of an object is not one of them: there the
                // newline separates the properties, and the properties are
                // separated by a comma.
                let mut crossed_newline = false;
                if self.peek().kind == TokenKind::Newline
                    && precedence::CONCAT >= min
                    && self.dialect.the_newline_inside_a_bracket_continues_the_expression()
                    && matches!(self.expected_bracket, Some(")") | Some("]"))
                    && self.the_next_line_begins_with_a_value()
                {
                    crossed_newline = true;
                    self.skip_newlines();
                }
                // The implicit concatenation of v2: two values side by side
                // are one value. It binds like the dot, and the dot is
                // looser than the arithmetic.
                if precedence::CONCAT < min || !self.starts_a_concatenation() {
                    // Measured on the binary of v2.0.19: the line that
                    // begins with an operator continues the one before it, and
                    // the rule is only about a line that ends: the question of
                    // the ternary that stops the list of the parameters of v2
                    // is not a continuation, and asking the line below for it
                    // walked the parser forever (measured, the
                    // `x := 1 + 1 ? 2 : 3`).
                    if self.peek().kind == TokenKind::Newline
                        && (self.the_next_line_begins_with_an_operator()
                            || (self.dialect.is_the_v1()
                                && self.the_next_line_is_a_continuation_line_of_the_v1(
                                    self.position,
                                )))
                        && !self.the_next_line_begins_with_a_comma()
                        && !self.the_next_line_carries_a_hotkey()
                    {
                        self.skip_newlines();
                        // Measured on the binary of the v2.0.33: the line
                        // that begins with the dot is the member of the
                        // value that came before it: the `x.Add("a")` of one
                        // line and the `.OnEvent(...)` of the next are one
                        // chain, and the tree refused it with
                        // "Unexpected "."".
                        //
                        // The dot that reaches into a value is the one that
                        // has no space after it: the space that is before it
                        // may be the indentation of the line.
                        if (self.at_op(&["."]) && !self.the_space_after_is_there())
                            || (self.dialect.policy().parser.the_chain_may_be_skipped
                                && self.at_op(&["?"])
                                && self.the_question_mark_asks_whether_there_is_a_value())
                        {
                            left = self.parse_suffixes(left, true, false)?;
                        }
                        continue;
                    }
                    return Ok(left);
                }
                // Measured on the binary of v2.0.19: two values
                // side by side are one value, and the space between them is
                // what makes it so. Without the space, v2 refuses and names
                // the value that came too close.
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 does not ask for the space: the
                // `x := "a""b"` is the text `a"b`.
                if self.dialect.the_space_separates_the_values()
                    && !self.peek().spaced
                    && !crossed_newline
                {
                    return Err(self.error(format!(
                        "Missing space or operator before this.\n     Specifically: {}",
                        the_source_of_the_rest_of_the_line(self, self.position)
                    )));
                }
                let right = self.parse_binary(precedence::CONCAT + 1)?;
                let line = left.line();
                // Measured on the binary of v1.1.37.02: the operand that is
                // not there poisons the concatenation that holds it, and the
                // implicit one as well -- `"a" (1 +) "b"` is the empty text,
                // and so is `"a" StrLen("abc")() "b"`.
                if self
                    .dialect
                    .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
                    && (the_operand_is_not_there(&left) || the_operand_is_not_there(&right))
                {
                    left = Node::Unset { line };
                    continue;
                }
                left = Node::Binary {
                    op: BinaryOp::Concat,
                    left: Box::new(left),
                    right: Box::new(right),
                    line,
                };
                continue;
            };
            // Measured on the binary of v2.0.19: the star that
            // ends the argument of a call is the spread of the argument, and
            // not a multiplication: the value that was read is the whole
            // argument, and the parser leaves the star to the list of the
            // arguments.
            if matches!(op, BinaryOp::Multiply)
                && self.the_star_spreads_the_argument
                && self.the_star_ends_this_argument()
            {
                return Ok(left);
            }
            if prec < min {
                return Ok(left);
            }
            // Measured on the binary of v1.1.37.02: the operator that wants
            // a number and follows a literal text is the start of a new
            // operand, and the two are joined: the `"X=" -1*gmX` is the
            // "X=" and the -(1*gmX), and the `"a" + 1` is the "a1".
            // Measured on the binary of v1.1.37.02: the join of a literal
            // text and the sign or the address that follows it is not the
            // join of a text that was written in parentheses: the
            // `"5abc" & 3` is the "5abc" joined to the address of the 3,
            // while the `("5abc") & 3` is the bitwise and of the text and
            // the number, which is the empty text.
            let the_left_ends_in_a_group = self.position > 0
                && self.tokens.get(self.position - 1).is_some_and(|token| {
                    token.kind == TokenKind::Op && token.value == ")"
                });
            if self.dialect.is_the_v1()
                && the_v1_operand_ends_in_a_literal(&left)
                && !the_left_ends_in_a_group
                && the_operator_wants_a_number(op)
            {
                let unary = match op {
                    BinaryOp::Add => Some(UnaryOp::Plus),
                    BinaryOp::Subtract => Some(UnaryOp::Negate),
                    BinaryOp::Multiply => Some(UnaryOp::Deref),
                    BinaryOp::BitwiseAnd => Some(UnaryOp::Address),
                    _ => None,
                };
                if let Some(unary) = unary {
                    let token = self.next();
                    let operand = self.parse_binary(prec + 1)?;
                    // Measured on the binary of v1.1.37.02: the operand that
                    // is not there poisons the join that holds it, as it
                    // poisons every other operation -- the `x = % "a"+` and
                    // the `x := "a" +` are the empty text, and not the "a"
                    // that the join of the literal and of nothing answers.
                    if self
                        .dialect
                        .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
                        && the_operand_is_not_there(&operand)
                    {
                        return Ok(Node::Unset { line: token.line });
                    }
                    let right = Node::Unary {
                        op: unary,
                        operand: Box::new(operand),
                        line: token.line,
                    };
                    left = Node::Binary {
                        op: BinaryOp::Concat,
                        left: Box::new(left),
                        right: Box::new(right),
                        line: token.line,
                    };
                    continue;
                }
            }
            let token = self.next();
            // Measured on the binary of v1.1.37.02: the dot that joins two
            // values and that has no operand after it is refused at the load
            // with "Ambiguous or invalid use of "."." and the text that comes
            // from the dot -- the `x := "a" .` and the `x = % "a" .` are
            // refused with the dot, and the `f("a" .)` with the dot and the
            // bracket that closes the list.
            if op == BinaryOp::Concat
                && self.dialect.is_the_v1()
                && !the_operand_is_not_there(&left)
                && let Some(refusal) =
                    self.the_refusal_of_the_dot_without_an_operand(self.position - 1)
            {
                return Err(refusal);
            }
            // Measured on the binary of v2.0.19: the or-maybe
            // wants a variable on its left, and the v2 refuses the script at
            // the load when it is another value. The text that is named is
            // the rest of the line, from the operator.
            if op == BinaryOp::Coalesce
                && !matches!(
                    left,
                    Node::Var { .. }
                        | Node::DynamicName { .. }
                        | Node::Unary {
                            op: UnaryOp::Address,
                            ..
                        }
                )
                && !self.dialect.policy().parser.an_expression_may_be_the_left_of_the_maybe
            {
                return Err(self.error(format!(
                    "Syntax error.\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, self.position.saturating_sub(1))
                )));
            }
            // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the
            // two question marks that are glued are the `??`, and the `??`
            // whose operand is not there -- a bracket, a comma, a colon or the
            // end of the script follows it -- is refused at the load with
            // "Missing operand." and the text from the operator: `IsSet(y??)`
            // names `??)`, `x := [y??, 1]` names `??, 1]`, `x := (y??)` names
            // `??)` and the `x := y??` that ends the file names `??`. The
            // bracket that closes the list is not named the way it is named
            // when any other operator wants an operand there.
            //
            // The `??` reads the line that comes after it the way every
            // operator does, so the newlines are gone over before the token
            // that follows is read.
            if op == BinaryOp::Coalesce && !self.dialect.is_the_v1() {
                let mut at = self.position;
                while self
                    .tokens
                    .get(at)
                    .is_some_and(|token| token.kind == TokenKind::Newline)
                {
                    at += 1;
                }
                let the_operand_is_not_there = match self.tokens.get(at) {
                    None => true,
                    Some(after) => match after.kind {
                        TokenKind::Eof | TokenKind::Newline => true,
                        TokenKind::Op => matches!(after.value.as_str(), ")" | "]" | "," | ":"),
                        _ => false,
                    },
                };
                if the_operand_is_not_there {
                    return Err(SyntaxError {
                        message: format!(
                            "Missing operand.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(
                                self,
                                self.position.saturating_sub(1)
                            )
                        ),
                        line: token.line,
                        column: token.column,
                    });
                }
            }
            // Measured on the binary of v2.0.19: an operator
            // that wants a number may not follow a literal text. The error
            // is named when the expression that holds the operator is done,
            // so it waits here.
            // The group of v2 is not a literal: `("a") + 0` is a value
            // that is not a constant string, and v2 refuses it at the run.
            let closed = self
                .tokens
                .get(self.position.saturating_sub(2))
                .map(|token| token.value == ")")
                .unwrap_or(false);
            if self.pending_literal.is_none()
                && !closed
                && the_literal_is_a_text(&left)
                && the_operator_wants_a_number(op)
                // Measured on the binary of v1.1.37.02: the
                // sum of the v1 joins a text and a number, and the operator
                // that wants a number may follow a literal text when it is
                // the sum.
                && !(self.dialect.policy().runtime.add_concatenates && op == BinaryOp::Add)
                // The v1 joins the text and the operand the operator
                // starts: the literal text is never the left of the
                // arithmetic.
                && !self.dialect.is_the_v1()
            {
                self.pending_literal = Some(self.the_pending_literal(self.position - 1));
            }
            // The value that should follow the operator is not there, and
            // v2 names the operator anyway.
            if self.pending_literal.is_some() && !self.the_operand_is_there() {
                let pending = self.pending_literal.take().expect("the operator");
                return Err(self.the_literal_error(&pending, self.position, false));
            }
            let next = if right_associative { prec } else { prec + 1 };
            let right = self.parse_binary(next)?;
            // Measured on the binary of v2.1-alpha.39: the operand of an
            // operator may not be the keyword `unset`, and the load refuses
            // it. The operand on the left is read first, and the `&&`, the
            // `||` and the `??` name the left one for the operand on the
            // right; the `??` takes an unset on its left.
            if self.dialect.policy().runtime.an_operator_refuses_the_unset_operand {
                let left_is_unset = the_node_is_the_unset_keyword(&left)
                    || matches!(
                        &left,
                        Node::Binary {
                            op: BinaryOp::Coalesce,
                            right,
                            ..
                        } if the_node_is_the_unset_keyword(right)
                    );
                let right_is_unset = the_node_is_the_unset_keyword(&right);
                if (left_is_unset && op != BinaryOp::Coalesce)
                    || (right_is_unset && op != BinaryOp::Coalesce)
                {
                    let side = if left_is_unset
                        || matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::Coalesce)
                    {
                        "left"
                    } else {
                        "right"
                    };
                    return Err(SyntaxError {
                        message: format!("This operator's {side} operand must not be unset."),
                        line: token.line,
                        column: token.column,
                    });
                }
            }
            // Measured on the binary of v2.0.19: the keyword of
            // the absent value may not be the class of the `is` -- `x is unset`
            // is a "Syntax error." at the load -- because the absent value has
            // no class.
            if op == BinaryOp::Is && !self.dialect.policy().runtime.the_absent_value_may_be_the_class_of_the_is
                && let Node::Var { name, .. } = &right
                    && name.eq_ignore_ascii_case("unset") {
                        return Err(SyntaxError {
                            message: "Syntax error.".into(),
                            line: token.line,
                            column: token.column,
                        });
                    }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the operand that is not there poisons the operation that holds
            // it: the `1 +` is the empty text. The `&&` and the `||` are the
            // exception: the left side decides, and the answer is one or
            // zero -- the `0 and` is zero, and the `1 or` is one.
            if self
                .dialect
                .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            {
                if op == BinaryOp::And || op == BinaryOp::Or {
                    if the_operand_is_not_there(&left) {
                        return Ok(Node::Unset { line: token.line });
                    }
                } else if the_operand_is_not_there(&left) || the_operand_is_not_there(&right) {
                    // Measured on the binary of AutoHotkey v1.1.37.02: the item
                    // of the list of a line that collapses keeps the shape of its
                    // expression -- the operand that is not there takes the place
                    // of the left side of the operation of the lowest precedence
                    // -- and the collapse reads the target of the statement in
                    // its place. A statement of its own line keeps the poison.
                    if self.dialect.is_the_v1()
                        && self.in_the_items_of_the_list_of_the_v1
                        && let Some(carried) =
                            the_operation_that_carries_the_operand_that_is_not_there(
                                &left, op, &right, token.line,
                            )
                    {
                        return Ok(carried);
                    }
                    left = Node::Unset { line: token.line };
                    continue;
                }
            }
            left = Node::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: token.line,
            };
        }
    }

    /// The binary operator that comes next, if there is one.
    pub(super) fn peek_binary_op(&self) -> Option<(BinaryOp, u8, bool)> {
        let token = self.peek();
        if token.kind == TokenKind::Op {
            // The dot that reaches into a value is not the operator that
            // joins two values, and the operator wants a space on both
            // sides: `a . b` joins two values, and `a. b` is an error.
            //
            // Measured on the binary of v2.0.19: a dot that
            // begins the line that continues the one above is the operator
            // even when it is not indented -- `x := "a"` and `. "b"` on the
            // next line join the two texts.
            if token.value == "." && !(token.spaced && self.the_space_after_is_there()) {
                let begins_a_line =
                    self.position > 0 && self.tokens[self.position - 1].kind == TokenKind::Newline;
                // Measured on the binary of v2.0.19: the dot
                // that ends the line continues it, so the operand of it is
                // on the line below.
                let ends_the_line = self
                    .tokens
                    .get(self.position + 1)
                    .map(|token| token.kind == TokenKind::Newline)
                    .unwrap_or(false);
                if !((begins_a_line && self.the_space_after_is_there()) || ends_the_line) {
                    return None;
                }
            }
            let (op, prec, right) = match token.value.as_str() {
                "**" => (BinaryOp::Power, precedence::POWER, !self.dialect.is_the_v1()),
                "*" => (BinaryOp::Multiply, precedence::MULTIPLICATIVE, false),
                "/" => (BinaryOp::Divide, precedence::MULTIPLICATIVE, false),
                "//" => (BinaryOp::IntegerDivide, precedence::MULTIPLICATIVE, false),
                "+" => (BinaryOp::Add, precedence::ADDITIVE, false),
                "-" => (BinaryOp::Subtract, precedence::ADDITIVE, false),
                "<<" => (BinaryOp::ShiftLeft, precedence::SHIFT, false),
                ">>" => (BinaryOp::ShiftRight, precedence::SHIFT, false),
                ">>>" => (BinaryOp::ShiftRightUnsigned, precedence::SHIFT, false),
                "&" => (BinaryOp::BitwiseAnd, precedence::BIT_AND, false),
                "^" => (BinaryOp::BitwiseXor, precedence::BIT_XOR, false),
                "|" => (BinaryOp::BitwiseOr, precedence::BIT_OR, false),
                "." => (BinaryOp::Concat, precedence::CONCAT, false),
                "~=" => (BinaryOp::RegexMatch, precedence::REGEX, false),
                "!~=" => (BinaryOp::RegexNotMatch, precedence::REGEX, false),
                ">" => (BinaryOp::Greater, precedence::COMPARE, false),
                ">=" => (BinaryOp::GreaterEqual, precedence::COMPARE, false),
                "<" => (BinaryOp::Less, precedence::COMPARE, false),
                "<=" => (BinaryOp::LessEqual, precedence::COMPARE, false),
                "=" => (BinaryOp::Equal, precedence::EQUAL, false),
                "==" => (BinaryOp::StrictEqual, precedence::EQUAL, false),
                "!=" => (BinaryOp::NotEqual, precedence::EQUAL, false),
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the `<>` is the `!=` of the v1, and the v2 does not know it.
                "<>" if self.dialect.the_lexer_knows_the_legacy_operators() => {
                    (BinaryOp::NotEqual, precedence::EQUAL, false)
                }
                "!==" => (BinaryOp::StrictNotEqual, precedence::EQUAL, false),
                "&&" => (BinaryOp::And, precedence::AND, false),
                "||" => (BinaryOp::Or, precedence::OR, false),
                "??" if !self.dialect.is_the_v1() => (BinaryOp::Coalesce, precedence::COALESCE, true),
                _ => return None,
            };
            return Some((op, prec, right));
        }
        if token.kind == TokenKind::Keyword {
            let (op, prec, right) = match token.value.to_lowercase().as_str() {
                "and" => (BinaryOp::And, precedence::AND, false),
                "or" => (BinaryOp::Or, precedence::OR, false),
                "is" => (BinaryOp::Is, precedence::MEMBERSHIP, false),
                _ => return None,
            };
            return Some((op, prec, right));
        }
        None
    }

    /// Whether the token that comes next starts a value.
    ///
    /// The implicit concatenation of v2 is two values side by side, so the
    /// parser has to know where a value may begin. The keywords that are
    /// operators are not among them: `not` is one, and `and` and `or` are
    /// two.
    pub(super) fn starts_expression(&self) -> bool {
        let token = self.peek();
        match token.kind {
            TokenKind::Number | TokenKind::String | TokenKind::UnclosedText | TokenKind::Name => {
                true
            }
            // A parenthesis opens a value: the concatenation of v2 takes it
            // as the value that follows the one before it.
            TokenKind::Op if token.value == "(" => true,
            // The percent sign opens a name that the script builds, and it
            // is a value of the concatenation: `"a" %x%` is the text and the
            // value of the variable that `x` names.
            TokenKind::Op if token.value == "%" => true,
            TokenKind::Keyword => {
                let word = token.value.to_lowercase();
                if word == "true" || word == "false" {
                    return true;
                }
                if word == "super" {
                    return self.tokens.get(self.position + 1).is_some_and(|next| {
                        next.kind == TokenKind::Op
                            && !next.spaced
                            && matches!(next.value.as_str(), "." | "[" | "(")
                    });
                }
                // Measured on the binary of the v2.0.33: the name of a class
                // of the dialect and the name of a function of the machine
                // are values: the `"a" class` and the `"a" ExitApp` are one
                // text, and the tree refused them with "This Class cannot
                // be used as an output variable.".
                if matches!(
                    crate::lexer::the_refusal_of_a_word(&word),
                    Some(TheRefusal::Func) | Some(TheRefusal::Class)
                ) {
                    return true;
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the words of the v1 may be the name of a
                // variable, and a variable is a value: the operators are the
                // ones that do not begin one.
                if self.dialect.the_words_may_be_the_name_of_a_variable() {
                    return !matches!(word.as_str(), "and" | "or" | "not");
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the `if` and the `while` of the v1 may come
                // inside the line of the condition of an `if`, and the
                // condition of them may be written without parentheses: the
                // `if (0) if 1 = 1` is accepted.
                if self.in_the_condition_of_an_if
                    && self.dialect.the_control_flow_may_be_a_value()
                    && (word == "if" || word == "while")
                {
                    return true;
                }
                // A call has parentheses after the name.
                match self.tokens.get(self.position + 1) {
                    Some(next) => next.kind == TokenKind::Op && next.value == "(",
                    None => false,
                }
            }
            _ => false,
        }
    }

    /// Measured on the binary of v2.0.33: a line that begins with a binary
    /// operator continues the expression of the line above: the `#HotIf`
    /// condition `WinActive("a")` and `or WinActive("b")` on the next line
    /// are one condition.
    pub(super) fn the_next_line_begins_with_question(&self) -> bool {
        if self.peek().kind != TokenKind::Newline {
            return false;
        }
        let mut at = self.position + 1;
        while self
            .tokens
            .get(at)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            at += 1;
        }
        self.tokens
            .get(at)
            .is_some_and(|token| token.kind == TokenKind::Op && (token.value == "?" || token.value == "??"))
    }

    pub(super) fn the_next_line_begins_with_a_binary_operator(&mut self) -> bool {
        let at = self.position;
        while self
            .tokens
            .get(self.position)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            self.position += 1;
        }
        let is_keyword_call = self.peek().kind == TokenKind::Keyword
            && matches!(
                self.peek().value.to_lowercase().as_str(),
                "and" | "or" | "is" | "not"
            )
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|n| {
                    n.kind == TokenKind::Op
                        && ((n.value == "(" && !n.spaced)
                            || (self.dialect.is_the_v1()
                                && (n.value == "=" || the_assignment_operator(&n.value).is_some())))
                });
        let answer = !is_keyword_call
            && (self.peek_binary_op().is_some()
                || self.at_op(&["?"])
                || (!self.dialect.is_the_v1() && self.at_an_assignment_operator()))
            && !self.tokens[self.position..]
                .iter()
                .take_while(|token| token.kind != TokenKind::Newline)
                .any(|token| token.kind == TokenKind::Op && token.value == "::");
        self.position = at;
        answer
    }

    /// Whether the line that comes next begins with a value.
    ///
    /// Measured on the binary of the v2.0.33: inside a bracket the newline
    /// is not the end of the expression, and the values of the line that
    /// follows are a part of it.
    pub(super) fn the_next_line_begins_with_a_value(&mut self) -> bool {
        let at = self.position;
        while self.position < self.tokens.len()
            && self.tokens[self.position].kind == TokenKind::Newline
        {
            self.position += 1;
        }
        let answer = self.starts_expression();
        self.position = at;
        answer
    }

    /// Whether the value that follows may be the one of a concatenation.
    ///
    /// Measured on the binary of v2.0.19: the percent sign
    /// that closes a name that the script builds is the end of it, and not
    /// the beginning of another one: `%x%` is one name, and not the value
    /// of `x` and the name of another variable.
    pub(super) fn starts_a_concatenation(&self) -> bool {
        let token = self.peek();
        if token.kind == TokenKind::Op && token.value == "%" {
            return self.derefs == 0;
        }
        // In v1, unary `!`, `~`, `++`, `--`, and `not` can begin an implicit
        // concatenation operand (e.g. `x = "" !y`, `"a" ~1`, `"menu_" ++ id`).
        if self.dialect.is_the_v1()
            && ((token.kind == TokenKind::Op
                && matches!(token.value.as_str(), "!" | "~" | "++" | "--"))
                || (token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("not")))
        {
            return true;
        }
        self.starts_expression()
    }

    /// Whether the value that follows the operator is there.
    ///
    /// Measured on the binary of v2.0.19: the line that
    /// ends with an operator continues on the next one, and the newlines
    /// of the continuation are not a part of it.
    pub(super) fn the_operand_is_there(&mut self) -> bool {
        if self.peek().kind == TokenKind::Newline && self.the_line_continues() {
            self.skip_newlines();
        }
        self.starts_expression()
    }

    /// The refusal of the dot of the v1 that joins two values and that has no
    /// operand after it.
    ///
    /// Measured on the binary of v1.1.37.02: the `x := "a" .` and the
    /// `x = % "a" .` are refused with "Ambiguous or invalid use of "."." and
    /// the dot, the `x := "a" . ` with a space at the end of the line and the
    /// `x := "a" . ; c` with a comment as well, and the `f("a" .)` with the dot
    /// and the bracket that closes the list.
    ///
    /// The line that ends with the dot goes on at the line that begins with an
    /// operator, and the refusal is not one then: the `x := "a" .` that the
    /// `+ 1` of the next line follows is the "a1". The comma that separates the
    /// parameters of a call is not a refusal either: the `f("a" ., 1)` is a
    /// script that loads.
    ///
    /// The refusal of a dot that ends the line waits for the rest of the load:
    /// the complaint of a line that holds no action comes before it -- the
    /// `x := "a" .` that the `1` of the next line follows is refused with the
    /// line of the `1`.
    pub(super) fn the_refusal_of_the_dot_without_an_operand(
        &mut self,
        at_the_dot: usize,
    ) -> Option<SyntaxError> {
        let token = self.peek().clone();
        let the_value_ends = matches!(token.kind, TokenKind::Newline | TokenKind::Eof)
            || (token.kind == TokenKind::Op
                && self.expected_bracket == Some(token.value.as_str()));
        if !the_value_ends {
            return None;
        }
        let dot = self.tokens.get(at_the_dot);
        let refusal = SyntaxError {
            message: format!(
                "Ambiguous or invalid use of \".\"\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at_the_dot)
            ),
            line: dot.map(|dot| dot.line).unwrap_or(token.line),
            column: dot.map(|dot| dot.column).unwrap_or(token.column),
        };
        if matches!(token.kind, TokenKind::Newline | TokenKind::Eof) {
            if token.kind == TokenKind::Newline
                && self.the_next_line_begins_with_an_operator()
                && !self.the_next_line_carries_a_hotkey()
            {
                return None;
            }
            if self.the_dot_without_an_operand.is_none() {
                self.the_dot_without_an_operand = Some(refusal);
            }
            return None;
        }
        Some(refusal)
    }

    /// Whether the line that comes next begins with an operator.
    ///
    /// Measured on the binary of v2.0.19: a line that
    /// begins with an operator continues the one before it, and the
    /// increment and the decrement are not among them.
    pub(super) fn the_next_line_begins_with_an_operator(&self) -> bool {
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        let Some(token) = self.tokens.get(at) else {
            return false;
        };
        if token.kind == TokenKind::Op && (token.value == "++" || token.value == "--") {
            return false;
        }
        if token.kind == TokenKind::Keyword
            && matches!(
                token.value.to_lowercase().as_str(),
                "and" | "or" | "is" | "not"
            )
            && self
                .tokens
                .get(at + 1)
                .is_some_and(|n| {
                    n.kind == TokenKind::Op
                        && ((n.value == "(" && !n.spaced)
                            || (self.dialect.is_the_v1()
                                && (n.value == "=" || the_assignment_operator(&n.value).is_some())))
                })
        {
            return false;
        }
        the_token_is_an_operator(token)
    }

    /// Whether the line continues on the next one.
    ///
    /// Measured on the binary of v2.0.19: a line that ends
    /// with an operator continues on the next one, and the empty lines
    /// between the two are not a part of it. The increment and the
    /// decrement are not among the operators: the line that ends with one
    /// of them wants an operand, and it does not continue.
    pub(super) fn the_line_continues(&self) -> bool {
        self.the_line_continues_at(self.position)
    }

    /// Whether the line continues on the next one, at the given place.
    ///
    /// Measured on the binary of v2.0.19: a line that ends
    /// with an operator continues on the next one, and the empty lines
    /// between the two are not a part of it. The increment and the
    /// decrement are not among the operators: the line that ends with one
    /// of them wants an operand, and it does not continue.
    pub(super) fn the_line_continues_at(&self, at: usize) -> bool {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 merges the line that begins with an operator with the one before
        // it, and not the other way round.
        if !self.dialect.a_line_that_ends_with_an_operator_continues() {
            return false;
        }
        let Some(token) = self.the_token_before(at) else {
            return false;
        };
        match token.kind {
            TokenKind::Op => matches!(
                token.value.as_str(),
                "(" | "["
                    | ","
                    | "?"
                    | ":"
                    | "=>"
                    // Measured on the binary of v2.0.19: the
                    // line that ends with the dot of the concat continues on
                    // the next one, the way the one that ends with the other
                    // operators does.
                    | "."
                    | "!"
                    | "~"
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "//"
                    | "**"
                    | "<<"
                    | ">>"
                    | ">>>"
                    | "&"
                    | "^"
                    | "|"
                    | "~="
                    | "!~="
                    | ">"
                    | ">="
                    | "<"
                    | "<="
                    | "="
                    | "=="
                    | "!="
                    | "!=="
                    | "&&"
                    | "||"
                    | "??"
                    | ":="
                    | "??="
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "//="
                    | ".="
                    | "&="
                    | "|="
                    | "^="
                    | "<<="
                    | ">>="
                    | ">>>="
            ),
            TokenKind::Keyword => {
                // Measured on the binary of v2.0.19: the line
                // that ends with the word of the negation continues as well:
                // `c := NOT` and the name of the operand on the line below is
                // the negation of it.
                matches!(
                    token.value.to_lowercase().as_str(),
                    "and" | "or" | "is" | "not"
                )
            }
            _ => false,
        }
    }

    /// The token that comes before the given place, without the newlines
    /// that the continuation of a line skipped.
    pub(super) fn the_token_before(&self, at: usize) -> Option<&Token> {
        let mut at = at;
        while at > 0 {
            at -= 1;
            let token = &self.tokens[at];
            if token.kind != TokenKind::Newline {
                return Some(token);
            }
        }
        None
    }

    /// The statement that is being read, and the token that cannot be
    /// there.
    ///
    /// Measured on the binary of v2.0.19: the text is the
    /// statement and the token, and the newline of the statement is a
    /// space in it.
    pub(super) fn the_statement_so_far(&self) -> String {
        let start = self.statement_start.min(self.position);
        the_source_of_a_definition(self, start, self.position)
    }

    /// Whether the word that opens the statement may not be the name of a
    /// variable.
    ///
    /// Measured on the binary of v2.0.19: the words that are
    /// not operators -- `not`, `and`, `or` and `is` -- and the words that
    /// are reserved for a future of v2 -- `as`, `in` and `contains` -- may
    /// not be the name of a variable. The two words that are the values of
    /// the dialect -- `true` and `false` -- are values and not names.
    pub(super) fn the_word_may_not_be_a_name(&self) -> bool {
        let token = self.peek();
        if token.kind != TokenKind::Keyword {
            return false;
        }
        let word = token.value.to_lowercase();
        if word == "true" || word == "false" {
            return false;
        }
        matches!(
            crate::lexer::the_refusal_of_a_word(&word),
            Some(TheRefusal::Syntax) | Some(TheRefusal::Future)
        )
    }

    /// Whether an operand follows the word that opens the statement.
    pub(super) fn an_operand_follows_the_word(&self) -> bool {
        let Some(next) = self.tokens.get(self.position + 1) else {
            return false;
        };
        !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
            && !(next.kind == TokenKind::Op && next.value == "}")
    }

    /// The failure of a word that the language reserves.
    ///
    /// Measured on the binary of v2.0.19: the reason belongs
    /// to the word, and it is the same in every place where the word is
    /// refused. The words that begin a statement say that the word may not
    /// be the name of a variable; the words that are operators, the two
    /// that are the values of the dialect and the `super` are a syntax
    /// error; and the words that are reserved for a future of v2 say that
    /// they are reserved. The `ExitApp` is a function of the machine and
    /// the `Class` is a class of the dialect, and neither of them may be
    /// written to.
    ///
    /// The text that is named is the word alone.
    pub(super) fn the_error_of_the_refusal(&self, refusal: TheRefusal, token: &Token) -> SyntaxError {
        let message = match refusal {
            TheRefusal::Variable => format!(
                "The following reserved word must not be used as a variable name:\n{:?}",
                token.value
            ),
            TheRefusal::Syntax => format!("Syntax error.\n     Specifically: {}", token.value),
            TheRefusal::Future => {
                format!(
                    "Unexpected reserved word.\n     Specifically: {}",
                    token.value
                )
            }
            TheRefusal::Func => format!(
                "This Func cannot be used as an output variable.\n     Specifically: {}",
                token.value
            ),
            TheRefusal::Class => {
                "This Class cannot be used as an output variable.\n     Specifically: Class"
                    .to_string()
            }
        };
        SyntaxError {
            message,
            line: token.line,
            column: token.column,
        }
    }

    /// The failure of the reserved word that is the name of a variable.
    ///
    /// Measured on the binary of v2.0.19: the reason is the
    /// one of the word, and the text that is named is the word alone.
    pub(super) fn the_error_of_the_reserved_word_as_a_name(&self, at: usize) -> SyntaxError {
        let token = &self.tokens[at];
        let word = token.value.to_lowercase();
        let refusal = crate::lexer::the_refusal_of_a_word(&word).unwrap_or(TheRefusal::Variable);
        self.the_error_of_the_refusal(refusal, token)
    }

    /// The failure of the reserved word that is the name of a call.
    ///
    /// Measured on the binary of v2.0.19: the word alone at
    /// the start of a statement is a call, and the text that is named is
    /// the call with its parentheses: "not()".
    pub(super) fn the_error_of_the_reserved_word_as_a_call(&self, at: usize) -> SyntaxError {
        let token = &self.tokens[at];
        let word = token.value.to_lowercase();
        let message = match crate::lexer::the_refusal_of_a_word(&word) {
            Some(TheRefusal::Future) => "Unexpected reserved word.",
            _ => "Syntax error.",
        };
        SyntaxError {
            message: format!(
                "{message}\n     Specifically: {}",
                self.the_call_of_the_word(at)
            ),
            line: token.line,
            column: token.column,
        }
    }

    /// The call that the word at the head of the statement wanted to make.
    pub(super) fn the_call_of_the_word(&self, at: usize) -> String {
        let name = self.tokens[at].value.clone();
        let arguments = the_source_of_the_rest_of_the_line(self, at + 1);
        if arguments.is_empty() {
            return format!("{name}()");
        }
        if arguments.starts_with('(') {
            return format!("{name}{arguments}");
        }
        format!("{name}({arguments})")
    }

    /// Whether the word that opens the statement is the name of a variable.
    ///
    /// Measured on the binary of v2.0.19: the word that may
    /// not be the name of a variable says so when it is the name of one,
    /// and the operator of the assignment is what tells the two apart.
    pub(super) fn the_word_is_the_name_of_a_variable(&self) -> bool {
        let Some(next) = self.tokens.get(self.position + 1) else {
            return false;
        };
        next.kind == TokenKind::Op
            && (the_assignment_operator(&next.value).is_some()
                || (self.dialect.the_words_may_be_the_name_of_a_variable()
                    && self.dialect.policy().parser.assign_with_equal
                    && next.value == "="))
    }

    /// Whether the word that opens the statement is the name of a function.
    ///
    /// Measured on the binary of v2.0.19: the name of a
    /// function may be a word of the dialect -- `until() { }` is a function
    /// -- and the parenthesis that comes after it and a body are what make
    /// it a definition.
    pub(super) fn the_word_is_the_name_of_a_function(&self) -> bool {
        let Some(open) = self.tokens.get(self.position + 1) else {
            return false;
        };
        if open.kind != TokenKind::Op || open.value != "(" || open.spaced {
            return false;
        }
        self.a_definition_follows_at(self.position + 1)
    }

    /// The error of the reserved word that is not wanted.
    ///
    /// Measured on the binary of v2.0.19: the words that may
    /// not be the name of a variable say so -- "The following reserved word
    /// must not be used as a variable name:", and the words that are
    /// reserved for a future of v2 -- `in` and `contains` -- say "Unexpected
    /// reserved word.". The words that are not operators say "Syntax
    /// error.". The text that is named is the rest of the line, from the
    /// word.
    ///
    /// Measured on the binary of v2.0.19: the words that the
    /// v2 does not reserve are names, and the name of a function of the
    /// machine and the name of a class of the dialect may not be written
    /// to.
    pub(super) fn the_error_of_the_reserved_word(&self, at: usize) -> SyntaxError {
        let token = &self.tokens[at];
        let word = token.value.to_lowercase();
        let message = match crate::lexer::the_refusal_of_a_word(&word) {
            Some(TheRefusal::Future) => format!(
                "Unexpected reserved word.\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at)
            ),
            Some(TheRefusal::Syntax) => format!(
                "Syntax error.\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at)
            ),
            Some(TheRefusal::Func) => format!(
                "This Func cannot be used as an output variable.\n     Specifically: {}",
                token.value
            ),
            Some(TheRefusal::Class) => {
                "This Class cannot be used as an output variable.\n     Specifically: Class"
                    .to_string()
            }
            _ => format!(
                "The following reserved word must not be used as a variable name:\n{:?}",
                word
            ),
        };
        SyntaxError {
            message,
            line: token.line,
            column: token.column,
        }
    }

    /// The error of the character that is not a comment and not a directive.
    ///
    /// Measured on the binary of v2.0.19: the hash and the
    /// semicolon are illegal characters when they are glued to the token
    /// that comes before them. The one that is inside an expression is an
    /// illegal character in an expression, and the one that begins a
    /// statement is a line that holds no action.
    pub(super) fn the_error_of_the_illegal_character(&self, at: usize, in_an_expression: bool) -> SyntaxError {
        let token = &self.tokens[at];
        let text = the_text_of_the_illegal_character(self, at, in_an_expression);
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // text that the complaint of a character names has the escape of the
        // dialect expanded: the `x := 1;a`b` is refused with the symbol
        // ";a<backspace>" and the `x := a`b` of the v2 with the character that
        // the backtick carries.
        let text = self.the_escapes_of_the_text(&text);
        let message = if in_an_expression {
            if self.dialect.the_illegal_character_says_the_leftmost() {
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 says that the character is the leftmost
                // one of the line.
                format!(
                    "The leftmost character above is illegal in an expression.\n     Specifically: {text}"
                )
            } else {
                format!("Illegal character in expression.\n     Specifically: {text}")
            }
        } else {
            format!("This line does not contain a recognized action.\n     Specifically: {text}")
        };
        SyntaxError {
            message,
            line: token.line,
            column: token.column,
        }
    }

    /// The text with the escape of the dialect expanded.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// escape of the dialect is the backtick, and the character that follows it
    /// is what it stands for: the `a`b` is the text "a<backspace>".
    pub(super) fn the_escapes_of_the_text(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            if character == '`' {
                match characters.next() {
                    Some(next) => result.push(self.dialect.the_escape_of_the_dialect(next)),
                    None => result.push('`'),
                }
                continue;
            }
            result.push(character);
        }
        result
    }

    /// The error of the name that carries the backtick that the escape
    /// carries.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// backtick that the escape carries is an illegal character in an
    /// expression, and the complaint of the v1 names the symbol that begins
    /// at it.
    pub(super) fn the_error_of_the_escaped_backtick(&self, at: usize) -> SyntaxError {
        let token = &self.tokens[at];
        let text = the_symbol_of_the_escaped_backtick(self, at);
        SyntaxError {
            message: format!(
                "The leftmost character above is illegal in an expression.\n     Specifically: {text}"
            ),
            line: token.line,
            column: token.column,
        }
    }

    /// The error of the double deref that does not close.
    ///
    /// Measured on the binary of v2.0.19: the text that is
    /// named is the rest of the line, from the hash that opens it.
    pub(super) fn the_error_of_a_missing_ending(&self, at: usize) -> SyntaxError {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // opens the name of a variable with the percent sign, and the name
        // that is not closed is refused with a complaint of its own. The text
        // that it names is the operand of the name.
        if let Some(refusal) = self.the_refusal_of_the_escaped_percent_sign_of_a_name(at) {
            return refusal;
        }
        let run = the_source_of_the_operand(self, at);
        if let Some(refusal) = self
            .dialect
            .the_refusal_of_the_percent_sign_of_an_expression(&run, false)
        {
            return self.error(refusal);
        }
        let token = &self.tokens[at];
        SyntaxError {
            message: format!(
                "Missing ending \"%\"\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at)
            ),
            line: token.line,
            column: token.column,
        }
    }

    /// The refusal of the percent sign that an escape carries inside a name.
    ///
    /// Measured on the binary of v1.1.37.02: while the v1 looks for the
    /// percent sign that closes the name that a percent sign opened, the
    /// percent sign that an escape carries is refused with "Invalid `%." --
    /// the `x := a%b`%c` and the `x := %a`%b%` are refused with that text and
    /// the operand with its escapes read. An escape that carries another
    /// character is a part of the name, and the percent sign of a name that is
    /// not open is a literal: the `x := a%b%c`%d` loads.
    ///
    /// The `at` is the place of the percent sign that opens the name, or the
    /// place of the name.
    pub(super) fn the_refusal_of_the_escaped_percent_sign_of_a_name(&self, at: usize) -> Option<SyntaxError> {
        if !self.dialect.is_the_v1() {
            return None;
        }
        let (start, end) = the_operand_of_the_percent_sign(self, at);
        let from = self
            .tokens
            .get(start)
            .map(|token| (token.line, token.column))?;
        let to = self.the_end_of_the_tokens(end);
        // The source of the script is read, and not the values of the tokens:
        // the escape is in the source.
        let source = self.the_source_between(from, to);
        let escape = self.the_escape_char_of_the_line(from.0);
        let characters: Vec<char> = source.chars().collect();
        let mut index = 0usize;
        let mut a_name_is_open = false;
        while index < characters.len() {
            let character = characters[index];
            if character == escape {
                if a_name_is_open && characters.get(index + 1) == Some(&'%') {
                    return Some(self.error(format!(
                        "Invalid `%.\n     Specifically: {}",
                        the_source_of_the_operand(self, at)
                    )));
                }
                index += 2;
                continue;
            }
            if character == '%' {
                a_name_is_open = !a_name_is_open;
            }
            index += 1;
        }
        None
    }

    /// Whether the percent sign that is there closes the piece of a name that
    /// the script builds.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the v2 does
    /// not apply the rule of the operand of the v1 -- the percent sign that
    /// follows the expression closes the piece, and a space before it is not a
    /// refusal: the `a%b % c` is the name "a" and the piece `b`, and the
    /// `a%b % c%` is refused with the name `c%` that does not close. The
    /// expression of the piece is whole: `o.%RegexReplace(arg,
    /// "^(Cached|Current)",,,1)%` is the piece that the call answers, and a
    /// percent sign inside a text of the call does not close it -- the
    /// `o.%f("%", "p")%` is the name "%p".
    ///
    /// The v1 keeps the rule of its operand: the name that the percent sign
    /// opens is closed by a percent sign of the same operand.
    pub(super) fn the_percent_sign_closes_the_piece(&self, open: usize) -> bool {
        if !self.at_op(&["%"]) {
            return false;
        }
        !self.dialect.is_the_v1() || the_closing_is_in_the_operand(self, open, self.position)
    }

    /// The refusal of the name that the percent sign opens and does not close.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-26: the name that the
    /// percent sign opens ends at the percent sign that closes it, and the
    /// bracket that comes before it and closes nothing is the failure: the
    /// `msgbox % "[" str1 "]")` is refused with "Unexpected ")" and the line,
    /// and not with the missing ending of the name.
    ///
    /// The bracket that opens and does not close is a failure too: the
    /// `x := % "a" [1` is refused with "Missing "]"" and the line.
    ///
    /// The scan is of the line of the percent sign, and it counts the brackets
    /// that the name holds: the `x := % "a" (1)` closes its own bracket, and
    /// the `x := % "a" (1))` does not.
    ///
    /// The `at` is the place of the name, and the `open` is the place of the
    /// percent sign that opens it.
    pub(super) fn the_error_of_an_unclosed_name(&self, at: usize, open: usize) -> SyntaxError {
        if !self.dialect.the_unclosed_name_is_refused_by_the_bracket() {
            return self.the_error_of_a_missing_ending(at);
        }
        let line = self.tokens[open].line;
        // The brackets that are open where the percent sign is: the call that
        // holds the name is one of them, and the parenthesis that closes it
        // is not a bracket that closes nothing.
        let mut opened: Vec<(&str, u32)> = Vec::new();
        for token in self.tokens[self.statement_start..open].iter() {
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.value.as_str() {
                "(" => opened.push((")", token.column)),
                "[" => opened.push(("]", token.column)),
                "{" => opened.push(("}", token.column)),
                ")" | "]" | "}" => {
                    opened.pop();
                }
                _ => {}
            }
        }
        // The brackets that the name holds, and that are not closed yet, with
        // the bracket that closes each one of them.
        for token in self.tokens[open..].iter() {
            if token.kind == TokenKind::Eof || token.line != line {
                break;
            }
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.value.as_str() {
                "(" => opened.push((")", token.column)),
                "[" => opened.push(("]", token.column)),
                "{" => opened.push(("}", token.column)),
                ")" | "]" | "}" => {
                    let closes = opened.pop();
                    let closed = matches!(closes, Some((closing, _)) if closing == token.value);
                    if !closed {
                        // The bracket closes nothing: it is the failure.
                        return SyntaxError {
                            message: self.the_message_of_an_unexpected_token(token),
                            line: token.line,
                            column: token.column,
                        };
                    }
                }
                _ => {}
            }
        }
        if let Some((closing, column)) = opened.pop() {
            // The bracket that opens and does not close is the failure.
            return self.the_error_of_a_missing_bracket(closing, line, column);
        }
        self.the_error_of_a_missing_ending(at)
    }

    /// The expression that is inside a name that the script builds.
    ///
    /// The percent sign that closes the name is the end of it, and not the
    /// beginning of another one.
    ///
    /// Measured on the binary of v2.0.19: the operand that is
    /// not there means that the name does not close, and v2 says so: the
    /// error of the name names the rest of the line, from the name.
    ///
    /// The `at` is the place of the name, and the `open` is the place of the
    /// percent sign that opens it.
    pub(super) fn the_expression_of_a_dynamic_name(
        &mut self,
        at: usize,
        open: usize,
    ) -> Result<Node, SyntaxError> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // text that is between the percent signs of the v1 is the name of a
        // variable and not an expression: the "not" of the `arr%not%` is the
        // name of a variable and not the operator of an expression, and the
        // v1 answers with the empty text because the script has no variable
        // of that name.
        if self.dialect.is_the_v1() {
            // Measured on the binary of v1.1.37.02: the percent sign that an
            // escape carries inside the name is refused before the name is
            // read: the `x := %a`%b%` is refused with "Invalid `%.".
            if let Some(refusal) = self.the_refusal_of_the_escaped_percent_sign_of_a_name(open) {
                return Err(refusal);
            }
            let kind = self.peek().kind;
            if kind == TokenKind::Name || kind == TokenKind::Keyword {
                let token = self.next();
                // Measured on the binary of AutoHotkey v1.1.37.02: the
                // backslash is not a letter of a name in an expression, and
                // the name that the script builds holds one: the
                // `x := %a\b%` is refused with the symbol that begins at the
                // backslash.
                if let Some(refusal) = self.the_refusal_of_the_backslash(&token) {
                    return Err(refusal);
                }
                return Ok(Node::Var {
                    name: token.value,
                    line: token.line,
                });
            }
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
            // the name that the percent sign opens is closed by a percent sign
            // of the same operand, and the operand that holds no percent sign
            // that closes it is a name that is not closed. The v1 refuses it
            // before it reads the name: the `a\b% := 1` is refused with
            // "This parameter contains a variable name missing its ending
            // percent sign." and the operand "a\b%".
            if !the_operand_holds_the_closing_percent_sign(self, open) {
                return Err(self.the_error_of_a_missing_ending(open));
            }
        }
        self.derefs += 1;
        let value = self.parse_expression();
        self.derefs -= 1;
        match value {
            Ok(value) => Ok(value),
            Err(error) => {
                if error.message.starts_with("Missing operand.") {
                    return Err(self.the_error_of_a_missing_ending(at));
                }
                Err(error)
            }
        }
    }

    /// The piece that the percent signs of a name that the script builds make.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text that is between the percent signs of the v1 is the name of a
    /// variable and not an expression: the `pPen%4%` is the name "pPen" --
    /// the "4" is not the name of a variable -- and the `pPen%num%` is the
    /// name "pPen" and the value of the variable `num`. The `arr%4%` of a
    /// script that has the variable `arr4` is the name "arr" and not the
    /// name "arr4", and the answer of the v1 is the empty text.
    ///
    /// A piece of the v1 that is not the name of a variable adds nothing to
    /// the name.
    pub(super) fn the_piece_of_the_percent_signs(&self, value: Node) -> DynamicPiece {
        if !self.dialect.is_the_v1() {
            return DynamicPiece::Value(Box::new(value));
        }
        match value {
            Node::Var { name, line } => DynamicPiece::Value(Box::new(Node::Var { name, line })),
            _ => DynamicPiece::Text(String::new()),
        }
    }

    /// The refusal of the percent sign that is inside a name.
    ///
    /// Measured on the binary of v2.0.19: the percent sign
    /// that is inside a name that the script builds is not a value, and v2
    /// says "Syntax error." and the rest of the line, from it.
    pub(super) fn the_error_of_a_percent_inside(&self, at: usize) -> SyntaxError {
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // refuses the reference that is empty with "Empty variable reference
        // (%%).", and the text that it names is the operand of the name.
        let run = the_source_of_the_operand(self, at);
        if let Some(refusal) = self
            .dialect
            .the_refusal_of_the_percent_sign_of_an_expression(&run, true)
        {
            return self.error(refusal);
        }
        self.error(format!(
            "Syntax error.\n     Specifically: {}",
            the_source_of_the_rest_of_the_line(self, at)
        ))
    }

    /// The refusal of the point of the operand.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name that the script builds may not carry a point: the `x := a.b%c` is
    /// refused with "Ambiguous or invalid use of \".\"" and the text that it
    /// names is the operand from its first point to its end.
    ///
    /// The v1 refuses the point before it refuses anything else of the name:
    /// the `x := a.b% c` is refused with the point and not with the percent
    /// sign, and the `x := a."b"%c` is refused with the point and not with
    /// the text of the member.
    ///
    /// The `at` is the place of the token that holds the percent sign, or the
    /// place of the point of a member.
    pub(super) fn the_refusal_of_the_point_of_the_operand(&self, at: usize) -> Option<SyntaxError> {
        let (start, end) = the_operand_of_the_percent_sign(self, at);
        let text = the_source_of_the_tokens(self, start, end);
        let point = text.find('.')?;
        if !text[point..].contains('%') {
            return None;
        }
        let refusal = self
            .dialect
            .the_refusal_of_the_point_of_an_operand(&text[point..])?;
        Some(self.error(refusal))
    }

    /// The pieces of a name that the script builds.
    ///
    /// Measured on the binary of v2.0.19: the name of the
    /// dynamic variable reference is the text that is written and the values
    /// of the expressions, and the space between two of them is what tells
    /// that the name is over: `MyArray%i%` is one name and `MyArray %i%` is
    /// the variable `MyArray` and the value of the variable `i`.
    ///
    /// The first piece is the text that is written, and the ones that come
    /// after it are the values of the expressions between the percent signs.
    ///
    /// The place of the name is where the text that is named begins: the
    /// error of the name that does not close names the rest of the line
    /// from there.
    pub(super) fn the_pieces_of_a_dynamic_name(
        &mut self,
        first: String,
        at: usize,
        line: u32,
    ) -> Result<Vec<DynamicPiece>, SyntaxError> {
        let mut pieces = vec![DynamicPiece::Text(first)];
        while self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
            let open = self.position;
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 refuses the point of the operand before it reads the
            // name: the `x := a.b%c` is refused with the point.
            if let Some(refusal) = self.the_refusal_of_the_point_of_the_operand(open) {
                return Err(refusal);
            }
            self.next();
            if self.at_op(&["%"]) {
                return Err(self.the_error_of_a_percent_inside(self.position));
            }
            let value = self.the_expression_of_a_dynamic_name(at, open)?;
            if !self.the_percent_sign_closes_the_piece(open) {
                return Err(self.the_error_of_an_unclosed_name(at, open));
            }
            self.next();
            pieces.push(self.the_piece_of_the_percent_signs(value));
            // Measured on the binary of v1.1.37.02: the text that is glued
            // after the closing percent is a part of the name: the
            // `Gdip_Draw%whichFunc%C` is the "Gdip_Draw", the whichFunc and
            // the "C".
            //
            // Measured on the binary of the v2.0.33: the v2 reads it the same
            // way: the `%a%b` with the value "x" of `a` is the variable "xb",
            // and the space between the closing percent and the text is what
            // tells that the name is over.
            // Measured on the binaries of v1.1.37.02, of v2.0.33 and of
            // v2.1-alpha.39: a number that is glued after the closing percent
            // is a part of the name as well -- the `a%b%1` with the value "x"
            // of `b` is the name "ax1", and the `%F%1` with the value "S" of
            // `F` is the name "S1". A text that is glued is not a part of it:
            // the `%F%"x"` is refused with "Missing space or operator before
            // this.".
            if matches!(self.peek().kind, TokenKind::Name | TokenKind::Number)
                && !self.peek().spaced
            {
                let suffix = self.next();
                pieces.push(DynamicPiece::Text(suffix.value));
            }
        }
        let _ = line;
        Ok(pieces)
    }

    /// The pieces of a name that the script builds, the first of them being
    /// the value of an expression.
    ///
    /// Measured on the binary of v2.0.19: the percent signs
    /// that open and that close a piece may have a space around them, and
    /// the pieces that follow are joined without a space.
    pub(super) fn the_pieces_after_the_percent(
        &mut self,
        value: Node,
    ) -> Result<Vec<DynamicPiece>, SyntaxError> {
        let mut pieces = vec![self.the_piece_of_the_percent_signs(value)];
        loop {
            // Glued literal name/number suffixes (e.g. `_Key_` in `o.%c%_Key_%k%()`)
            // and glued `%expr%` pieces may alternate arbitrarily.
            if matches!(self.peek().kind, TokenKind::Name | TokenKind::Number)
                && !self.peek().spaced
            {
                let suffix = self.next();
                pieces.push(DynamicPiece::Text(suffix.value));
                continue;
            }
            if self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
                let open = self.position;
                if let Some(refusal) = self.the_refusal_of_the_point_of_the_operand(open) {
                    return Err(refusal);
                }
                self.next();
                if self.at_op(&["%"]) {
                    return Err(self.the_error_of_a_percent_inside(self.position));
                }
                let value = self.the_expression_of_a_dynamic_name(open, open)?;
                if !self.the_percent_sign_closes_the_piece(open) {
                    return Err(self.the_error_of_an_unclosed_name(open, open));
                }
                self.next();
                pieces.push(self.the_piece_of_the_percent_signs(value));
                continue;
            }
            break;
        }
        Ok(pieces)
    }

    /// The error of the operand that is not there.
    ///
    /// Measured on the binary of v2.0.19: the operator that
    /// wants the operand names the failure, and the token that cannot be
    /// there is named with it. A brace that closes a block is not an
    /// operand that is missing: it is a token that cannot be there, and
    /// the statement it is in is named with it.
    ///
    /// The text that is named is the rest of the line: "Missing operand."
    /// and the operator and the rest of the line when the operator wanted
    /// an operand, and "Syntax error." and the rest of the line when the
    /// operator begins a value.
    pub(super) fn the_error_of_a_missing_operand(&self, token: &Token) -> SyntaxError {
        let start = self.tokens.get(self.statement_start).unwrap_or(token);
        let message = match token.kind {
            // Measured on the binary of v2.0.19: the dot is
            // the member of a value that is not there, and the text that is
            // named is the rest of the line, from the dot.
            TokenKind::Op if token.value == "." => format!(
                "Syntax error.\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, self.position.saturating_sub(1))
            ),
            // Measured on the binary of v2.0.19: a brace that
            // closes a block is not an operand that is missing: it is a
            // token that cannot be there, and the statement it is in is
            // named with it.
            TokenKind::Op if matches!(token.value.as_str(), ")" | "}" | "]") => self
                .the_message_of_a_bracket(
                    &format!("Unexpected {:?}", token.value),
                    &self.the_statement_so_far(),
                ),
            // The colon of the ternary is a part of the question that is
            // not there.
            TokenKind::Op if token.value == ":" => "A \":\" is missing its \"?\"".to_string(),
            // Measured on the binary of v2.0.19: the hash and the
            // semicolon that are not a directive and not a comment are illegal
            // characters in an expression, and the text of the expression is
            // named.
            TokenKind::Op if the_token_is_an_illegal_character(self.dialect, token) => {
                return self
                    .the_error_of_the_illegal_character(self.position.saturating_sub(1), true);
            }
            // An operator may not begin a value.
            TokenKind::Op if token.value != "," => {
                // Measured on the binary of v2.0.19: the text
                // of the failure is not there when the operator is the last
                // item of a list.
                if self.the_operator_is_the_last_item_of_a_list() {
                    return SyntaxError {
                        message: "Syntax error.".to_string(),
                        line: start.line,
                        column: start.column,
                    };
                }
                let rest =
                    the_source_of_the_rest_of_the_line(self, self.position.saturating_sub(1));
                match self.the_operator_that_wants_the_operand() {
                    // Measured on the binary of v2.0.19: the
                    // text that is named begins at the operator, and it is
                    // the source of the line from there: `x := 1 === 1` names
                    // "=== 1".
                    Some(at) => {
                        format!(
                            "Missing operand.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, at)
                        )
                    }
                    None => format!("Syntax error.\n     Specifically: {rest}"),
                }
            }
            // The operand is not there, and the operator that wants it
            // names the failure.
            _ => {
                let mut text = String::new();
                if let Some(operator) = self.the_token_before(self.position.saturating_sub(1)) {
                    text.push_str(&operator.value);
                }
                let rest =
                    the_source_of_the_rest_of_the_line(self, self.position.saturating_sub(1));
                if !rest.is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&rest);
                }
                format!("Missing operand.\n     Specifically: {text}")
            }
        };
        SyntaxError {
            message,
            line: start.line,
            column: start.column,
        }
    }

    /// Whether the operator that may not begin a value is the last item of
    /// a list.
    ///
    /// Measured on the binary of v2.0.19: the text of the
    /// "Syntax error." is not there when the operator is the last item of the
    /// arguments of a call or of the items of an array. The group and the
    /// object are not lists, and the text is there.
    pub(super) fn the_operator_is_the_last_item_of_a_list(&self) -> bool {
        // The closing bracket of the list comes after the operator.
        let Some(next) = self.tokens.get(self.position) else {
            return false;
        };
        if next.kind != TokenKind::Op || !matches!(next.value.as_str(), ")" | "]") {
            return false;
        }
        // The bracket that holds the operator is the one that is open.
        let mut depth = 0usize;
        let mut index = self.position;
        while index > 0 {
            index -= 1;
            let token = &self.tokens[index];
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.value.as_str() {
                ")" | "]" | "}" => depth += 1,
                "(" | "[" | "{" => {
                    if depth > 0 {
                        depth -= 1;
                        continue;
                    }
                    // The items of an array are a list.
                    if token.value == "[" {
                        return true;
                    }
                    // The arguments of a call are a list, and the parenthesis
                    // of a call is the one that follows a name.
                    if token.value == "(" {
                        return self
                            .tokens
                            .get(index.saturating_sub(1))
                            .map(|before| {
                                before.kind == TokenKind::Name || before.kind == TokenKind::Keyword
                            })
                            .unwrap_or(false);
                    }
                    return false;
                }
                _ => {}
            }
        }
        false
    }

    /// The operator that wanted the operand that is not there.
    ///
    /// Measured on the binary of v2.0.19: the operator that
    /// joins two values wants an operand, and so do the compound
    /// assignments and the question of the ternary. The plain assignment
    /// does not: `x := * 2` is a "Syntax error." and not a "Missing
    /// operand.".
    pub(super) fn the_operator_that_wants_the_operand(&self) -> Option<usize> {
        let at = self.position.saturating_sub(2);
        let token = self.the_token_before(self.position.saturating_sub(1))?;
        let wants = match token.kind {
            TokenKind::Op => matches!(
                token.value.as_str(),
                "**" | "*"
                    | "/"
                    | "//"
                    | "+"
                    | "-"
                    | "<<"
                    | ">>"
                    | ">>>"
                    | "&"
                    | "^"
                    | "|"
                    | "~="
                    | "!~="
                    | ">"
                    | ">="
                    | "<"
                    | "<="
                    | "="
                    | "=="
                    | "!="
                    | "!=="
                    | "&&"
                    | "||"
                    | "??"
                    | "?"
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "//="
                    | ".="
                    | "&="
                    | "|="
                    | "^="
                    | "<<="
                    | ">>="
                    | ">>>="
            ),
            TokenKind::Keyword => {
                matches!(token.value.to_lowercase().as_str(), "and" | "or" | "is")
            }
            _ => false,
        };
        if wants { Some(at) } else { None }
    }

    /// The operators with one side, and the values.
    ///
    /// The word `not` binds looser than `!` and looser than the
    /// comparisons: `not x = 3` is `not (x = 3)`, the way v2 reads it.
    pub(super) fn parse_unary(&mut self) -> Result<Node, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_unary_inner())
    }

    pub(super) fn parse_unary_inner(&mut self) -> Result<Node, SyntaxError> {
        // Measured on the binary of the v2.0.33: the line that continues may
        // begin with the sign of a value. The `f(` of one line and the `-2` of
        // the next is one argument, -2, and the `x := 1 ||` of one line and
        // the `!2` of the next is one expression. The tree read the sign as
        // the operator of a value that is not there, and refused the script
        // with "Missing operand.".
        if self.peek().kind == TokenKind::Newline && self.the_line_continues() {
            self.skip_newlines();
        }
        let (tok_line, tok_column, is_v1_qmark, op, is_not_kw) = {
            let token = self.peek();
            let is_q = token.kind == TokenKind::Op && token.value == "?";
            let unary_op = if token.kind == TokenKind::Op {
                match token.value.as_str() {
                    "-" => Some(UnaryOp::Negate),
                    "+" => Some(UnaryOp::Plus),
                    "!" => Some(UnaryOp::Not),
                    "~" => Some(UnaryOp::BitwiseNot),
                    "*" if self.dialect.is_the_v1() => Some(UnaryOp::Deref),
                    "&" => Some(UnaryOp::Address),
                    "++" => Some(UnaryOp::PreIncrement),
                    "--" => Some(UnaryOp::PreDecrement),
                    _ => None,
                }
            } else {
                None
            };
            let is_not =
                token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("not");
            (token.line, token.column, is_q, unary_op, is_not)
        };
        if self.dialect.is_the_v1() && is_v1_qmark {
            return Ok(Node::Literal {
                value: LiteralValue::Text("".into()),
                line: tok_line,
            });
        }
        if let Some(op) = op {
            let at_the_operator = self.position;
            self.bump();
            // The power binds tighter than the sign and the bitwise
            // operators: `-2 ** 2` is `-(2 ** 2)`, the way v2 reads
            // it. The increment and the decrement bind tighter than
            // the power, so they take only the value.
            let at_the_operand = self.position;
            let operand = match op {
                UnaryOp::PreIncrement | UnaryOp::PreDecrement => self.parse_unary()?,
                _ => self.parse_binary(precedence::POWER)?,
            };
            // Measured on the binary of v2.1-alpha.39: the operand of an
            // operator may not be the keyword `unset`, and the load
            // refuses it with the words of the operand on the right.
            if self.dialect.policy().runtime.an_operator_refuses_the_unset_operand
                && op != UnaryOp::Address
                && the_node_is_the_unset_keyword(&operand)
            {
                return Err(SyntaxError {
                    message: "This operator's right operand must not be unset.".to_string(),
                    line: tok_line,
                    column: tok_column,
                });
            }
            // Measured on the binary of v2.0.33: unary `&` (VarRef)
            // requires a variable (`&x`, `&%a%`), refusing property
            // accesses (`&savedPos.x`), index expressions (`&a[1]`), and
            // literals (`&123`) at load time with `"&" requires a variable.`.
            // The v2.1 takes the reference of a property or of an item:
            // `&obj.prop` and `&obj[i]` are virtual references to the
            // place, while the v2 refuses them at the load.
            // Measured on the binary of v2.1-alpha.39: the `&` of an item
            // is refused at the load with "\"&\" requires a variable.",
            // the way the v2 refuses it; the `&` of a property is still
            // the virtual reference of the v2.1.
            let inner_operand = {
                let mut cur = &operand;
                while let Node::Group { items, .. } = cur
                    && items.len() == 1
                {
                    cur = &items[0];
                }
                cur
            };
            let virtual_ref = self.dialect.policy().parser.the_struct_keyword_is_known
                && matches!(inner_operand, Node::Property { .. });
            if !self.dialect.is_the_v1()
                && op == UnaryOp::Address
                && !virtual_ref
                && !matches!(
                    inner_operand,
                    Node::Var { .. }
                        | Node::DynamicName { .. }
                        | Node::Assign { .. }
                        | Node::AssignDynamic { .. }
                )
                // Measured on the binary of v2.0.33: the mark that
                // follows the reference is refused before the reference
                // is -- `IsSet(&o.p?)` is refused with "Syntax error."
                // and the text from the `?`, and `x := [&o.p?, 1]` with
                // "Syntax error." and the text from the `?`. The
                // reference is refused when no such mark follows it.
                && !self.a_mark_without_an_expression_follows()
            {
                return Err(SyntaxError {
                    message: "\"&\" requires a variable.".to_string(),
                    line: tok_line,
                    column: tok_column,
                });
            }
            // Measured on the binary of v2.0.19: the
            // increment of a value that cannot be written is refused at
            // the load, and the source of the operator is named with it.
            if matches!(op, UnaryOp::PreIncrement | UnaryOp::PreDecrement)
                && the_increment_of_the_value_is_refused(self.dialect, &operand)
            {
                return Err(self.error(format!(
                    "Invalid assignment.\n     Specifically: {}",
                    the_source_of_the_tokens(self, at_the_operator, self.position)
                )));
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: the operand
            // of the increment that is not a literal and that cannot be
            // written is the operand that is not there -- the `x := ++f()`
            // and the `x := ++("a")` are scripts that run, and the value of
            // the expression is the empty text.
            if matches!(op, UnaryOp::PreIncrement | UnaryOp::PreDecrement)
                && the_increment_of_the_value_is_the_operand_that_is_not_there(
                    self.dialect, &operand,
                )
            {
                return Ok(Node::Unset { line: tok_line });
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the sign of the v1 is part of the number that was written:
            // the `+0x10` is "0x10", and the `-00123` is "-123", and the
            // `-1.50` is "-1.50". The sign of a number that is not a
            // literal is an operation of its own, and so is the sign of
            // a number that is in a group: the `-(1.50)` is the number
            // that the group holds, negated.
            if self.dialect.the_number_keeps_the_text_that_was_written()
                && matches!(op, UnaryOp::Negate | UnaryOp::Plus)
                && !self.the_operand_is_a_group(at_the_operand)
                && let Node::Literal {
                    value: LiteralValue::Number(text),
                    line,
                } = operand
            {
                let text = match op {
                    UnaryOp::Negate => the_text_of_the_negated_number(&text),
                    _ => text,
                };
                return Ok(Node::Literal {
                    value: LiteralValue::Number(text),
                    line,
                });
            }
            if !self.dialect.the_number_keeps_the_text_that_was_written()
                && op == UnaryOp::Negate
                && !self.the_operand_is_a_group(at_the_operand)
                && matches!(operand, Node::Literal { value: LiteralValue::Float(_), .. })
                && self
                    .tokens
                    .get(at_the_operand)
                    .is_some_and(|t| t.kind == TokenKind::Number && t.value == "9223372036854775808")
            {
                return Ok(Node::Literal {
                    value: LiteralValue::Integer(i64::MIN),
                    line: tok_line,
                });
            }
            // Measured on the binary of AutoHotkey v1.1.37.02 the operand that is not there poisons the
            // operation that holds it: the `not 1 +` is the empty text.
            if the_operand_is_not_there(&operand) {
                return Ok(Node::Unset { line: tok_line });
            }
            return Ok(Node::Unary {
                op,
                operand: Box::new(operand),
                line: tok_line,
            });
        }
        if is_not_kw {
            self.bump();
            let operand = self.parse_binary(precedence::NOT)?;
            // Measured on the binary of v2.1-alpha.39: the operand of an
            // operator may not be the keyword `unset`, and the load refuses
            // it with the words of the operand on the right.
            if self.dialect.policy().runtime.an_operator_refuses_the_unset_operand
                && the_node_is_the_unset_keyword(&operand)
            {
                return Err(SyntaxError {
                    message: "This operator's right operand must not be unset.".to_string(),
                    line: tok_line,
                    column: tok_column,
                });
            }
            if the_operand_is_not_there(&operand) {
                return Ok(Node::Unset { line: tok_line });
            }
            return Ok(Node::Unary {
                op: UnaryOp::NotWord,
                operand: Box::new(operand),
                line: tok_line,
            });
        }
        self.parse_primary()
    }

    /// Whether the operand that begins at the place is a group.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// sign of the v1 is part of the number that was written, and a group
    /// keeps the sign out of it: the `-(1.50)` is the number that the
    /// group holds, negated, and not the number that was written.
    pub(super) fn the_operand_is_a_group(&self, at: usize) -> bool {
        let mut index = at;
        while self
            .tokens
            .get(index)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            index += 1;
        }
        self.tokens
            .get(index)
            .is_some_and(|token| token.kind == TokenKind::Op && token.value == "(")
    }

    pub(super) fn parse_fat_arrow_body(&mut self, line: u32) -> Result<Node, SyntaxError> {
        let token = self.peek();
        if token.kind == TokenKind::Eof
            || (token.kind == TokenKind::Op
                && matches!(token.value.as_str(), ")" | "]" | "}" | ","))
        {
            return Ok(Node::Unset { line });
        }
        let value = self.parse_expression()?;
        if !self.dialect.is_the_v1()
            && !self.dialect.policy().parser.the_chain_may_be_skipped
            && (matches!(value, Node::Unset { .. }) || the_node_is_the_unset_keyword(&value))
        {
            return Err(SyntaxError {
                message: "Syntax error.".to_string(),
                line,
                column: self.peek().column,
            });
        }
        Ok(value)
    }

    pub(super) fn parse_primary(&mut self) -> Result<Node, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_primary_inner())
    }

    pub(super) fn parse_primary_inner(&mut self) -> Result<Node, SyntaxError> {
        // The value that is read here is not a group unless the parenthesis
        // below makes it one.
        self.the_value_came_from_a_group = false;
        // Measured on the binary of v2.0.19: a line that
        // ends with an operator continues on the next one, and the empty
        // lines between the two are not a part of it.
        if self.peek().kind == TokenKind::Newline && self.the_line_continues() {
            self.skip_newlines();
        }
        let token = self.next();
        let node = match token.kind {
            TokenKind::Number => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the `++` and the `--` that come after a number
                // are the increment of the v1, and the number is a literal
                // here: the `x := 5++3` is the increment of a number that
                // cannot be written, and the value of it is the empty text.
                if self.dialect.the_increment_after_a_number_is_an_operator()
                    && self.at_op(&["++", "--"])
                    && (!self.dialect.the_space_separates_the_increment() || !self.peek().spaced)
                {
                    let operator = self.next();
                    let op = if operator.value == "++" {
                        UnaryOp::PostIncrement
                    } else {
                        UnaryOp::PostDecrement
                    };
                    let operand = Node::Literal {
                        value: the_literal_of_a_number(&token.value, self.dialect),
                        line: token.line,
                    };
                    return Ok(Node::Unary {
                        op,
                        operand: Box::new(operand),
                        line: token.line,
                    });
                }
                let value = the_literal_of_a_number(&token.value, self.dialect);
                Node::Literal {
                    value,
                    line: token.line,
                }
            }
            TokenKind::String => Node::Literal {
                value: LiteralValue::Text(token.value.into()),
                line: token.line,
            },
            TokenKind::UnclosedText => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 has no texts in the line of a command,
                // and the quote that is not closed there is not an error. The
                // text that is read as an expression is refused: the
                // `x := "abc` is refused with "Missing close-quote" and the
                // text that was read.
                //
                // Measured on the binary of the v2.0.33: the v2 refuses the
                // text that is not closed with the quote that opened it, and
                // it names the line of the script.
                if self.dialect.the_text_that_is_not_closed_is_named_alone() {
                    return Err(self.error(format!(
                        "Missing close-quote\n     Specifically: {}",
                        token.value
                    )));
                }
                let quote = token.quote.unwrap_or('"');
                return Err(self.error(format!(
                    "Missing \"{quote}\"\n     Specifically: {}",
                    token.value
                )));
            }
            TokenKind::Keyword => {
                // Measured on the binary of the v2.0.33: a word of the
                // language that is followed by a percent sign is not an
                // operator: it is the beginning of a name that the script
                // builds. The `is%mytype%(3)` is the call of the name
                // "isInteger" when the value of `mytype` is "Integer", and
                // the `IsInteger(3)` is the function of the v2 that answers
                // it.
                if self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
                    let at_the_name = self.position - 1;
                    let pieces = self.the_pieces_of_a_dynamic_name(
                        token.value.clone(),
                        at_the_name,
                        token.line,
                    )?;
                    let dynamic = Node::DynamicName {
                        pieces,
                        line: token.line,
                    };
                    return self.parse_suffixes(dynamic, true, false);
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the word that is an operator and that begins
                // the expression takes the value of the right side: the
                // `x := and 2` is one, and the `x := or 2` is one. The word
                // alone is the operand that is not there, and the value of
                // the expression is the empty text.
                if self.dialect.the_operand_that_is_not_there_is_not_refused() {
                    let word = token.value.to_lowercase();
                    if word == "and" || word == "or" {
                        if !self.starts_expression() {
                            return Ok(Node::Unset { line: token.line });
                        }
                        let operand = self.parse_binary(precedence::AND + 1)?;
                        return Ok(Node::Unary {
                            op: UnaryOp::Boolean,
                            operand: Box::new(operand),
                            line: token.line,
                        });
                    }
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the `if` and the `while` of the v1 may come
                // inside the line of the condition of an `if`: the
                // `if (0) if (1) x := 1` is accepted.
                if self.in_the_condition_of_an_if
                    && self.dialect.the_control_flow_may_be_a_value()
                    && (token.value.eq_ignore_ascii_case("if")
                        || token.value.eq_ignore_ascii_case("while"))
                {
                    return self.parse_the_control_of_a_condition(token);
                }
                // The `super` of v2 is the base of the class where the
                // method was defined. It is the only keyword of the v2 that
                // is neither a value nor a call.
                if token.value.eq_ignore_ascii_case("super") {
                    self.parse_super(token)?
                } else if self.at_op(&["("]) && !self.peek().spaced {
                    // A keyword that is a function name -- `PixelGetColor(10, 20)`
                    // -- is a call. The parenthesis that is spaced is not
                    // one: the concatenation of v2 takes the name and the
                    // value that follows it.
                    let call = self.parse_call(token.value.clone(), token.line)?;
                    return self.parse_suffixes(call, true, false);
                } else {
                    // The words that are values are the two below.
                    match token.value.to_lowercase().as_str() {
                        "true" => Node::Literal {
                            value: LiteralValue::Bool(true),
                            line: token.line,
                        },
                        "false" => Node::Literal {
                            value: LiteralValue::Bool(false),
                            line: token.line,
                        },
                        // The `Class` is a word of the language and a class
                        // type of the dialect: a script reads it as the
                        // class.
                        "class" => Node::Var {
                            name: token.value.clone(),
                            line: token.line,
                        },
                        _ => {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the words of the v1 may be the name
                            // of a variable: the `x := while` reads the
                            // variable "while".
                            let lower = token.value.to_lowercase();
                            // Measured on the binary of AutoHotkey v1.1.37.02 the words of the v1 may be the name
                            // of a variable: the `x := while` reads the
                            // variable "while". The operators of the v1 are
                            // operators and not names.
                            if (self.dialect.the_words_may_be_the_name_of_a_variable()
                                && !matches!(lower.as_str(), "and" | "or" | "not"))
                                || crate::builtins::find(&lower).is_some()
                                // The v2.1 adds `Throw` as a function: the
                                // word is still the statement at the head of a
                                // line, and here, as an operand, it is the name
                                // of the built-in.
                                || (lower == "throw" && self.dialect.policy().parser.a_throw_may_be_a_function)
                            {
                                Node::Var {
                                    name: token.value.clone(),
                                    line: token.line,
                                }
                            } else if let Some(refusal) =
                                crate::lexer::the_refusal_of_a_word(&token.value)
                            {
                                // The reason is the one of the word, and it
                                // is the same in every place.
                                return Err(self.the_error_of_the_refusal(refusal, &token));
                            } else {
                                return Err(SyntaxError {
                                    message: format!("{:?} is not a value", token.value),
                                    line: token.line,
                                    column: token.column,
                                });
                            }
                        }
                    }
                }
            }
            TokenKind::Name => {
                // Measured on the binary of the v2.0.33: a name that begins
                // with a number is refused, and the refusal of it is the
                // refusal of an expression: the refusal of the load that
                // comes before it is the one that is reported.
                if !self.dialect.the_numbers_may_be_names()
                    && token
                        .value
                        .starts_with(|character: char| character.is_ascii_digit())
                {
                    return Err(SyntaxError {
                        message: format!(
                            "This variable name starts with a number, which is not allowed:\n{}",
                            crate::lexer::the_name_of_a_message(
                                the_name_that_begins_with_a_number(&token)
                            )
                        ),
                        line: token.line,
                        column: token.column,
                    });
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the single quote is not a text in the v1, and
                // the symbol that begins with it is an illegal character in
                // an expression.
                if self.dialect.the_single_quote_is_not_a_text()
                    && the_symbol_begins_with_the_illegal_quote(&token)
                {
                    return Err(self.the_error_of_the_illegal_character(self.position - 1, true));
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the backtick that the escape carries is an
                // illegal character in an expression: the `x := a``b` is
                // refused with the symbol that begins at it.
                if self.dialect.the_escape_may_be_in_a_name() && token.value.contains('`') {
                    return Err(self.the_error_of_the_escaped_backtick(self.position - 1));
                }
                // Measured on the binary of AutoHotkey v1.1.37.02: the
                // backslash is not a letter of a name in an expression, and
                // it is an illegal character in an expression: the `x := a\b`
                // is refused with the symbol that begins at it.
                if let Some(refusal) = self.the_refusal_of_the_backslash(&token) {
                    return Err(refusal);
                }
                // Measured on the binary of v1.1.37.02: the
                // `new` of the v1 makes an instance of a class of the
                // script, and the name of the class follows it. The word is
                // not reserved: `new := 5` is a variable of the script, and
                // so is a `new` that no name follows.
                if self.dialect.the_new_makes_an_instance()
                    && token.value.eq_ignore_ascii_case("new")
                    && self.a_class_name_may_come_next()
                {
                    let instance = self.parse_new(token.line)?;
                    return self.parse_suffixes(instance, true, false);
                }
                // The v2.1 named function definition expression without outer
                // parentheses: `SetTimer(tick() { ... }, 1000)` or
                // `f := add(a, b) { return a + b }`.
                if self.dialect.policy().parser.a_function_definition_is_an_expression
                    && !self.in_block_header
                    && self.at_op(&["("])
                    && !self.peek().spaced
                    && self.a_brace_function_definition_follows_at(self.position)
                {
                    let name_token = Token {
                        kind: TokenKind::Name,
                        value: token.value.clone(),
                        line: token.line,
                        column: token.column,
                        spaced: false,
                        quote: None,
                    };
                    self.next(); // consume `(`
                    let definition = self.parse_a_function_definition(name_token, true, false)?;
                    let value = definition
                        .into_iter()
                        .next()
                        .unwrap_or(Node::Empty { line: token.line });
                    return self.parse_suffixes(value, true, false);
                }
                // Named fat-arrow expression in v2/v2.1:
                // `rt_wrapSpecificClass(p) => ...`, `member1 := mf(a, b) => ...`.
                if !self.dialect.is_the_v1()
                    && !self.in_block_header
                    && self.at_op(&["("])
                    && !self.peek().spaced
                    && self.at_the_parameters_of_an_arrow_function_at(self.position)
                {
                    self.next(); // consume `(`
                    let parameters = self.parse_parameters()?;
                    self.expect_op(")")?;
                    self.skip_newlines();
                    let arrow = self.expect_op("=>")?;
                    let body = self.parse_fat_arrow_body(arrow.line)?;
                    let lambda = Node::Lambda {
                        parameters,
                        body: Box::new(body),
                        line: token.line,
                    };
                    return self.parse_suffixes(lambda, true, false);
                }
                // The parenthesis that is spaced is not a call: the
                // concatenation of v2 takes the name and the value that
                // follows it, and the space is what tells them apart.
                if self.at_op(&["("]) && !self.peek().spaced {
                    // The answer of a call is a value, and the members of
                    // it are read the way the members of any other value
                    // are: `StrLen("abc").__Class`.
                    let call = self.parse_call(token.value.clone(), token.line)?;
                    return self.parse_suffixes(call, true, false);
                }
                // Measured on the binary of v2.0.33 (`v2.0.33:source/script.cpp`
                // SYM_ISSET): `IsSet` is an intrinsic operator in v2 that
                // requires `(` immediately after it (without space), and is
                // reserved as a variable name in fat-arrow parameters.
                if !self.dialect.is_the_v1() && token.value.eq_ignore_ascii_case("isset") {
                    if self.at_op(&["=>"]) {
                        return Err(SyntaxError {
                            message: format!(
                                "The following reserved word must not be used as a variable name:\n{:?}",
                                token.value
                            ),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    return Err(SyntaxError {
                        message: format!(
                            "Missing \"(\"\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, self.position - 1)
                        ),
                        line: token.line,
                        column: token.column,
                    });
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the escape that carries a percent sign makes the operand a
                // text and not the name of a variable: the `x := a`%b` is the
                // text "a%b", and the script loads.
                //
                // The name of a variable may not carry a percent sign: the
                // `a`%b := 5` is refused with the name of it.
                if the_name_carries_a_percent_sign(&token.value) {
                    return Ok(Node::Literal {
                        value: LiteralValue::Text(token.value.clone().into()),
                        line: token.line,
                    });
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the name of the v1 may not carry an illegal
                // character: the `x := a"b"` is a name with an illegal
                // character. The refusal is here and not above: the name of a
                // function is not a variable, and the v1 does not refuse it.
                //
                // Measured on the binary of v1.1.37.02: the length of the name
                // is checked before the letters of it -- the `x := <254>` and
                // the `f(<254>)` are refused with "Variable name too long."
                // and the name.
                if self.dialect.is_the_v1()
                    && let Some(refusal) = the_refusal_of_the_length_of_a_name(&token.value)
                {
                    return Err(SyntaxError {
                        message: refusal,
                        line: token.line,
                        column: token.column,
                    });
                }
                if let Some(refusal) = self.the_refusal_of_the_name(&token) {
                    // Measured on the binary of AutoHotkey v1.1.37.02 on
                    // 2026-11-27: the complaint of a character of the
                    // expression comes before the complaint of the name: the
                    // `x := a`b;c` is refused with the symbol that begins at
                    // the semicolon, and the `x := a`b + 1;c` with the name.
                    if let Some(character) = self.the_character_that_ends_the_name() {
                        return Err(character);
                    }
                    return Err(refusal);
                }
                let name = token.value;
                // Measured on the binary of AutoHotkey v1.1.37.02: the
                // `base` of the v1 is the base of the class where the method
                // was defined, and the word is only that word inside a
                // class and when a dot or a bracket follows it.
                if self.dialect.the_base_is_the_base_of_the_class()
                    && self.in_class
                    && name.eq_ignore_ascii_case("base")
                    && (self.at_op(&["."]) || self.at_op(&["["]))
                {
                    return self.parse_suffixes(Node::Super { line: token.line }, true, false);
                }
                // The name of a variable that the script builds: `MyArray%i%`
                // is the variable whose name is the text and the value of
                // `i`, and the space is what tells it apart from the
                // variable `MyArray` and the value of `i`. The percent sign
                // that closes a name that is being built is not one of them.
                if self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
                    let at_the_name = self.position - 1;
                    let pieces =
                        self.the_pieces_of_a_dynamic_name(name, at_the_name, token.line)?;
                    let dynamic = Node::DynamicName {
                        pieces,
                        line: token.line,
                    };
                    // Measured on the binary of v2.0.19: the
                    // increment after a name that the script builds is the
                    // increment of that variable -- `y%x%++` answers the old
                    // value and writes the new one -- and it binds the same
                    // way the increment of a plain name does.
                    if self.at_op(&["++", "--"])
                        && (!self.dialect.the_space_separates_the_increment()
                            || !self.dialect.is_the_v1()
                            || !self.peek().spaced)
                    {
                        let operator = self.next();
                        let op = if operator.value == "++" {
                            UnaryOp::PostIncrement
                        } else {
                            UnaryOp::PostDecrement
                        };
                        return Ok(Node::Unary {
                            op,
                            operand: Box::new(dynamic),
                            line: token.line,
                        });
                    }
                    // A name the script builds is a value like any other: it
                    // may be called, indexed or have a member read --
                    // `native%f%(params*)` is the call of the dynamic name.
                    return self.parse_suffixes(dynamic, true, false);
                }
                // The arrow function of v2 with one parameter: `a => a + 1`.
                if !self.dialect.is_the_v1() && self.at_op(&["=>"]) {
                    let arrow = self.next();
                    let body = self.parse_fat_arrow_body(arrow.line)?;
                    let parameters = vec![Parameter {
                        name: name.clone(),
                        default: None,
                        variadic: false,
                        by_ref: false,
                        optional: false,
                    }];
                    return Ok(Node::Lambda {
                        parameters,
                        body: Box::new(body),
                        line: token.line,
                    });
                }
                // `x++` and `x--`: the operator comes after the name, and
                // the space is what tells it apart from the concat -- unless
                // the dialect does not separate them.
                if self.at_op(&["++", "--"])
                    && (!self.dialect.the_space_separates_the_increment()
                        || !self.dialect.is_the_v1()
                        || !self.peek().spaced)
                {
                    let operator = self.next();
                    let op = if operator.value == "++" {
                        UnaryOp::PostIncrement
                    } else {
                        UnaryOp::PostDecrement
                    };
                    let operand = Node::Var {
                        name,
                        line: token.line,
                    };
                    return Ok(Node::Unary {
                        op,
                        operand: Box::new(operand),
                        line: token.line,
                    });
                }
                Node::Var {
                    name,
                    line: token.line,
                }
            }
            TokenKind::Op
                if !self.dialect.is_the_v1()
                    && token.value == "("
                    && self.at_the_parameters_of_an_arrow_function() =>
            {
                // The arrow function of v2: `(a, b) => a + b`. The body is
                // an expression, and the function closes over the scope
                // where it was written.
                let parameters = self.parse_parameters()?;
                self.expect_op(")")?;
                self.skip_newlines();
                let arrow = self.expect_op("=>")?;
                let body = self.parse_fat_arrow_body(arrow.line)?;
                Node::Lambda {
                    parameters,
                    body: Box::new(body),
                    line: token.line,
                }
            }
            TokenKind::Op if token.value == "%" => {
                // Measured on the binary of v2.0.19: the double
                // deref of v2 is a name that the script builds -- the value of
                // the expression is the name of the variable whose value is
                // the answer -- and the hash that does not close it is
                // refused with the text of the rest of the line.
                let open = self.position - 1;
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the v1 refuses the point of the operand before it reads the
                // name: the `x := %a.b%` is refused with the point.
                if let Some(refusal) = self.the_refusal_of_the_point_of_the_operand(open) {
                    return Err(refusal);
                }
                if self.at_op(&["%"]) {
                    return Err(self.the_error_of_a_percent_inside(self.position));
                }
                let value = self.the_expression_of_a_dynamic_name(open, open)?;
                let (value, maybe) = match value {
                    Node::Maybe { value, .. } if self.dialect.policy().parser.the_chain_may_be_skipped => {
                        (*value, true)
                    }
                    other => (other, false),
                };
                // Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27:
                // the backslash in the name that the script builds is an
                // illegal character in an expression, and the complaint of it
                // comes before the one of the name that is not closed: the
                // `x := %a\b%` is refused with "Illegal character in
                // expression." and the text that begins at the backslash.
                if let Some(error) = self.the_refusal_of_the_backslash_that_follows() {
                    return Err(error);
                }
                if !self.at_op(&["%"])
                    || (self.dialect.is_the_v1()
                        && !the_closing_is_in_the_operand(self, open, self.position))
                {
                    return Err(self.the_error_of_an_unclosed_name(open, open));
                }
                self.next();
                let mut pieces = self.the_pieces_after_the_percent(value)?;
                // Measured on the binary of the v2.0.33 and v1.1.37.02 (`%a%_%b%`,
                // `%CurrID%For`): text, v1 keywords, or further `%var%` derefs
                // glued without whitespace belong to the same dynamic name.
                loop {
                    if (matches!(self.peek().kind, TokenKind::Name | TokenKind::Number)
                        || (self.dialect.is_the_v1() && self.peek().kind == TokenKind::Keyword))
                        && !self.peek().spaced
                    {
                        let suffix = self.next();
                        pieces.push(DynamicPiece::Text(suffix.value));
                        continue;
                    }
                    if self.dialect.is_the_v1()
                        && self.at_op(&["%"])
                        && !self.peek().spaced
                        && self.derefs == 0
                    {
                        let next_open = self.position;
                        self.next();
                        if self.at_op(&["%"]) {
                            return Err(self.the_error_of_a_percent_inside(self.position));
                        }
                        let piece_val = self.the_expression_of_a_dynamic_name(next_open, next_open)?;
                        if !self.at_op(&["%"])
                            || !the_closing_is_in_the_operand(self, next_open, self.position)
                        {
                            return Err(self.the_error_of_an_unclosed_name(next_open, next_open));
                        }
                        self.next();
                        pieces.push(self.the_piece_of_the_percent_signs(piece_val));
                        continue;
                    }
                    break;
                }
                let name = Node::DynamicName {
                    pieces,
                    line: token.line,
                };
                if maybe {
                    return Ok(Node::Maybe {
                        value: Box::new(name),
                        from_a_group: false,
                        line: token.line,
                    });
                }
                name
            }
            TokenKind::Op if token.value == "(" => {
                // Measured on the binary of v2.0.19: a
                // parenthesis holds a list of the values, and the value of
                // the list is the last of them: `("a", "b")` is "b". Every
                // item of the list runs.
                //
                // The bracket that is not closed is the failure, and not the
                // operand that is not there inside it.
                //
                // In v2.1, `(params...) { body }` is an anonymous function
                // definition expression directly (e.g. `f := (a, b) { ... }`,
                // `gui.OnEvent("Click", (ctrl, info) { ... })`, or inside
                // grouping parens `((a, b) { return a + b })(3, 4)`).
                if self.dialect.policy().parser.a_function_definition_is_an_expression
                    && !self.in_block_header
                    && self.a_brace_function_definition_follows_at(self.position - 1)
                {
                    let name = format!("__anon_def_{}", self.anonymous_definitions);
                    self.anonymous_definitions += 1;
                    let synthetic = Token {
                        kind: TokenKind::Name,
                        value: name,
                        line: token.line,
                        column: token.column,
                        spaced: false,
                        quote: None,
                    };
                    let definition = self.parse_a_function_definition(synthetic, true, false)?;
                    let value = definition
                        .into_iter()
                        .next()
                        .unwrap_or(Node::Empty { line: token.line });
                    return self.parse_suffixes(value, true, false);
                }
                let mut items = Vec::new();
                // The v2.1 allows a function definition to be the value of
                // a parenthesis. The same parenthesis may be called at once:
                // `(f() { return 5 })()` is the call of `f`. The definition
                // keeps its name, the way a definition in the script does.
                if self.dialect.policy().parser.a_function_definition_is_an_expression
                    && self.peek().kind == TokenKind::Name
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|next| next.value == "(")
                    && self.a_definition_follows_at(self.position + 1)
                {
                    let definition = self.parse_name_statement()?;
                    if definition.len() == 1
                        && matches!(definition[0], Node::FunctionDef(..))
                    {
                        self.expect_op(")").map_err(|error| {
                            self.the_error_with_the_line_of_the_open_bracket(error, token.line)
                        })?;
                        self.the_value_came_from_a_group = true;
                        let value = definition
                            .into_iter()
                            .next()
                            .unwrap_or(Node::Empty { line: token.line });
                        // A parenthesis after the definition is the call of
                        // the function value: `(f() {})()`.
                        return self.parse_suffixes(value, true, false);
                    }
                }
                // The v2.1 also allows the definition to have no name inside
                // grouping parens: `(() { ... })()`.
                if self.dialect.policy().parser.a_function_definition_is_an_expression
                    && self.at_op(&["("])
                    && self.a_brace_function_definition_follows_at(self.position)
                {
                    // The parenthesis that opens the list of parameters.
                    self.next();
                    let name = format!("__anon_def_{}", self.anonymous_definitions);
                    self.anonymous_definitions += 1;
                    let synthetic = Token {
                        kind: TokenKind::Name,
                        value: name,
                        line: token.line,
                        column: token.column,
                        spaced: false,
                        quote: None,
                    };
                    let definition = self.parse_a_function_definition(synthetic, true, false)?;
                    self.expect_op(")").map_err(|error| {
                        self.the_error_with_the_line_of_the_open_bracket(error, token.line)
                    })?;
                    self.the_value_came_from_a_group = true;
                    let value = definition
                        .into_iter()
                        .next()
                        .unwrap_or(Node::Empty { line: token.line });
                    return self.parse_suffixes(value, true, false);
                }
                // The bracket that closes the group is the one that the
                // operand that is not there may meet.
                let outer_bracket = self.expected_bracket;
                let outer_header = self.in_block_header;
                self.expected_bracket = Some(")");
                self.in_block_header = false;
                // Measured on the binary of v2.0.19: the list
                // of nothing is a "Syntax error.", and the parenthesis that
                // closes it is named. The value that is not there at the
                // front of the list is a "Syntax error." too, and the comma
                // that names it is named.
                //
                // Measured on the binary of v1.1.37.02: the v1 reads them --
                // the `()` and the `(, 1)` load, and the value of the list
                // is blank.
                if (self.at_op(&[")"]) || self.at_op(&[","])) && !self.dialect.is_the_v1() {
                    return Err(self.error(format!(
                        "Syntax error.\n     Specifically: {}",
                        the_source_of_the_rest_of_the_line(self, self.position)
                    )));
                }
                loop {
                    // The bracket that the end of the line does not close.
                    if let Some(refusal) =
                        self.the_refusal_of_the_bracket_that_the_line_does_not_close()
                    {
                        return Err(refusal);
                    }
                    if self.dialect.is_the_v1() {
                        // The list may be written in more than one line, and
                        // the line that follows is a part of it only when it
                        // is a continuation line of the v1.
                        if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
                            self.skip_newlines();
                        }
                        // Measured on the binary of v1.1.37.02: the item that
                        // is not there keeps its place in the list of the v1
                        // -- the `(1,,2)`, the `(,1)` and the `(1,)` load.
                        if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                            items.push(Node::Empty { line: self.peek().line });
                            self.position += 1;
                            self.skip_the_newlines_of_a_list()?;
                            continue;
                        }
                        // The parenthesis that closes the list ends it: the
                        // `()` and the `(1,)` are lists that hold nothing.
                        if self.at_op(&[")"]) {
                            break;
                        }
                    }
                    let item = if items.is_empty() {
                        self.parse_expression()
                    } else {
                        self.the_item_that_may_be_an_assignment()
                    };
                    let item = match item {
                        Ok(item) => item,
                        Err(error) => return Err(self.the_error_of_the_bracket(error, ")", token.line)),
                    };
                    items.push(item);
                    // The group may be written in more than one line.
                    self.skip_the_newlines_of_a_list()?;
                    if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                        self.position += 1;
                        // The group may be written in more than one line.
                        self.skip_the_newlines_of_a_list()?;
                        // Measured on the binary of v1.1.37.02: the comma at
                        // the end of the list of the v1 leaves the item that
                        // is not there -- the `(1,)` holds it, and the value
                        // of the list is blank.
                        if self.dialect.is_the_v1() && self.at_op(&[")"]) {
                            items.push(Node::Empty { line: self.peek().line });
                            break;
                        }
                        // Measured on the binary of v2.0.19: a
                        // comma at the end of the list is a "Syntax error.",
                        // and the parenthesis that closes the list is named.
                        // The value that is not there in the middle of the
                        // list is a "Syntax error." too, and the comma that
                        // follows it is named. The v1 reads them: the loop
                        // takes the item that is not there, or ends at the
                        // parenthesis that closes the list.
                        if (self.at_op(&[")"]) || self.at_op(&[","]))
                            && !self.dialect.is_the_v1()
                        {
                            return Err(self.error(format!(
                                "Syntax error.\n     Specifically: {}",
                                the_source_of_the_rest_of_the_line(self, self.position)
                            )));
                        }
                        continue;
                    }
                    break;
                }
                self.expected_bracket = outer_bracket;
                self.in_block_header = outer_header;
                self.expect_op(")").map_err(|error| {
                    self.the_error_with_the_line_of_the_open_bracket(error, token.line)
                })?;
                // The item that is not there keeps the list of the v1: the
                // `(,)` is a list that holds the item that is not there, and
                // not the item alone -- the line stops at it.
                let holds_only_the_item_that_is_not_there = self.dialect.is_the_v1()
                    && items.len() == 1
                    && matches!(items[0], Node::Empty { .. });
                if items.len() == 1 && !holds_only_the_item_that_is_not_there {
                    self.the_value_came_from_a_group = true;
                    let item = items.pop().expect("the item of the group");
                    // Measured on the binary of v1.1.37.02: the text in
                    // parentheses is not the literal of the join of the
                    // arithmetic: `("5") + 1` is empty and `("5") * 2` is
                    // empty, while `"5" + 1` is "51" and `"5" * 2` is "50".
                    // The group keeps the text apart from the bare literal.
                    if self.dialect.is_the_v1()
                        && matches!(
                            item,
                            Node::Literal {
                                value: LiteralValue::Text(_),
                                ..
                            }
                        )
                    {
                        Node::Group {
                            items: vec![item],
                            line: token.line,
                        }
                    } else {
                        item
                    }
                } else {
                    Node::Group {
                        items,
                        line: token.line,
                    }
                }
            }
            TokenKind::Op if token.value == "[" => {
                // The literal of an array: `[a, b, c]`. The brackets of
                // an index are a suffix of a value, and these open one.
                self.the_open_of_a_bracket = self.position - 1;
                let mut items = Vec::new();
                // The bracket that closes the array is the one that the
                // operand that is not there may meet, and the comma that
                // separates the items ends the value that is being read.
                let outer_bracket = self.expected_bracket;
                let outer_comma = self.the_comma_ends_the_value;
                self.expected_bracket = Some("]");
                self.the_comma_ends_the_value = true;
                if !self.at_op(&["]"]) {
                    loop {
                        // The bracket that the end of the line does not close.
                        if let Some(refusal) =
                            self.the_refusal_of_the_bracket_that_the_line_does_not_close()
                        {
                            return Err(refusal);
                        }
                        self.skip_the_newlines_of_a_list()?;
                        // Measured on the binary of v2.0.19:
                        // the place that is not there keeps its place, and it
                        // has no value of its own. The place is a comma that
                        // follows a comma, and the literal may have many of
                        // them.
                        if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                            self.position += 1;
                            // The place that is not there and that is the
                            // last one is dropped: the commas at the end of
                            // the list add nothing.
                            if self.the_hole_is_the_last_one("]") {
                                let mut at = self.position;
                                while at < self.tokens.len() {
                                    let tok = &self.tokens[at];
                                    let is_end = (tok.kind == TokenKind::Newline
                                        && self.the_newlines_inside_a_bracket_may_be_skipped(at))
                                        || (tok.kind == TokenKind::Op && tok.value == ",");
                                    if !is_end {
                                        break;
                                    }
                                    at += 1;
                                }
                                self.position = at;
                                break;
                            }
                            items.push(None);
                            // The list may be written in more than one line.
                            self.skip_the_newlines_of_a_list()?;
                            continue;
                        }
                        // A comma at the end of the list is allowed, and the
                        // list may be written in more than one line.
                        if let Some(at) = self.the_bracket_that_closes_the_list_is_there("]") {
                            self.position = at;
                            break;
                        }
                        // The bracket that is not closed is the failure, and
                        // not the operand that is not there inside it.
                        // Measured on the binary of v2.0.19: the
                        // last item of an array literal may carry a star --
                        // `[a*]` is the items of `a` -- and the star of a
                        // multiplication is not it. A star with a comma after
                        // it is "Missing operand." with the text from the star.
                        let outer_spread = self.the_star_spreads_the_argument;
                        self.the_star_spreads_the_argument = !self.dialect.policy().parser.legacy_commands;
                        let parsed = self.parse_expression();
                        self.the_star_spreads_the_argument = outer_spread;
                        let mut item = match parsed {
                            Ok(item) => item,
                            Err(error) => return Err(self.the_error_of_the_bracket(error, "]", token.line)),
                        };
                        if self.at_op(&["*"]) {
                            let at = self.position;
                            let after = self.the_token_after_the_newlines();
                            let after_ends = matches!(
                                after,
                                Some(token)
                                    if token.kind == TokenKind::Op
                                        && (token.value == "]" || token.value == ",")
                            );
                            let after_is_a_comma = after
                                .map(|token| token.kind == TokenKind::Op && token.value == ",")
                                .unwrap_or(false);
                            let star = self.next();
                            // Measured on the binaries of v2.0.33 and of
                            // v2.1-alpha.39: a mark `?` that follows the star
                            // is refused at the load, and the v2.0.33 names
                            // the mark.
                            if let Some(refusal) =
                                self.the_refusal_of_the_mark_that_follows_the_star()
                            {
                                return Err(refusal);
                            }
                            if !after_ends || after_is_a_comma {
                                return Err(SyntaxError {
                                    message: format!(
                                        "Missing operand.\n     Specifically: {}",
                                        the_source_of_the_rest_of_the_line(self, at)
                                    ),
                                    line: star.line,
                                    column: star.column,
                                });
                            }
                            item = Node::Spread {
                                value: Box::new(item),
                                line: star.line,
                            };
                        }
                        items.push(Some(item));
                        // The list may be written in more than one line.
                        self.skip_the_newlines_of_a_list()?;
                        if !self.at_op(&[","]) {
                            break;
                        }
                        self.position += 1;
                        // The list may be written in more than one line.
                        self.skip_the_newlines_of_a_list()?;
                    }
                }
                // The array may be written in more than one line.
                self.skip_the_newlines_of_a_list()?;
                self.expected_bracket = outer_bracket;
                self.the_comma_ends_the_value = outer_comma;
                self.expect_op("]").map_err(|error| {
                    self.the_error_with_the_line_of_the_open_bracket(error, token.line)
                })?;
                // Measured on the binary of AutoHotkey v1.1.37.02 the literal of an array that holds the operand
                // that is not there is the operand that is not there: the
                // `a := [1 +]` is not an object, and the `IsObject(a)` is
                // zero.
                if self
                    .dialect
                    .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
                    && items
                        .iter()
                        .any(|item| item.as_ref().is_some_and(the_operand_is_not_there))
                {
                    return Ok(Node::Unset { line: token.line });
                }
                Node::ArrayLiteral {
                    items,
                    line: token.line,
                }
            }
            TokenKind::Op if token.value == "{" => {
                // The literal of an object: `{a: 1, b: 2}`. The braces of
                // a block open a statement, and these open a value.
                self.the_open_of_a_bracket = self.position - 1;
                self.the_object_literal(token.line)?
            }
            _ => {
                // Measured on v1.1.37.02 (`[.com, .de]`, `strSplit(num,.)`, `. . .`):
                // a leading `.` in an expression acts as an unset/empty concat
                // operand; if directly glued to a name/number (`.com`), consume
                // that suffix as part of the missing operand.
                if self.dialect.is_the_v1() && token.kind == TokenKind::Op && token.value == "." {
                    if matches!(self.peek().kind, TokenKind::Name | TokenKind::Number)
                        && !self.peek().spaced
                    {
                        self.next();
                    }
                    return Ok(Node::Unset { line: token.line });
                }
                // Measured on v1.1.37.02 (`myAPIKey := <your API key here> !!!`,
                // `localPath!~="\\$"`): a comparison/regex operator without a
                // left operand poisons the expression to blank in v1.
                if self.dialect.is_the_v1()
                    && token.kind == TokenKind::Op
                    && matches!(
                        token.value.as_str(),
                        "<" | ">" | "<=" | ">=" | "=" | "==" | "!=" | "<>" | "~="
                    )
                    && self.tokens.get(self.position).is_some_and(|next| {
                        matches!(
                            next.kind,
                            TokenKind::Name | TokenKind::Number | TokenKind::String
                        ) || (next.kind == TokenKind::Op && next.value == "(")
                    })
                {
                    return Ok(Node::Unset { line: token.line });
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 does not refuse the expression whose
                // operand is not there: the `x := 1 +` is accepted, and the
                // value of the expression is the empty text. The end of the
                // line is where the operand is not there, and so is the
                // bracket that closes the value that is being read: the
                // `x := (1 +)` is the empty text, and the `x := )` is
                // refused with "Unexpected ")"".
                // The comma that separates the items of a list ends the
                // value that is being read, the way the bracket that closes it
                // does.
                let the_value_ends = matches!(token.kind, TokenKind::Newline | TokenKind::Eof)
                    || (token.kind == TokenKind::Op
                        && (self.expected_bracket == Some(token.value.as_str())
                            || (token.value == ","
                                && (self.the_comma_ends_the_value || self.dialect.is_the_v1()))));
                if self.dialect.the_operand_that_is_not_there_is_not_refused() && the_value_ends {
                    // The token is not consumed: the statement ends there, or
                    // the bracket closes the value that is being read.
                    self.position -= 1;
                    return Ok(Node::Unset { line: token.line });
                }
                // The operand that the operator wants is not there.
                return Err(self.the_error_of_a_missing_operand(&token));
            }
        };
        self.parse_suffixes(node, true, false)
    }

    /// Whether the literal of an object that follows a value is closed.
    ///
    /// Measured on the binary of v2.0.19: the properties of
    /// the literal are not read when the brace follows a value: the failure
    /// is the brace, and not them. The braces are counted, and the literal is
    /// closed when the count goes back to zero.
    pub(super) fn the_object_literal_is_closed(&self) -> bool {
        let mut depth = 1;
        for token in self.tokens.iter().skip(self.position) {
            if token.kind == TokenKind::Op && token.value == "{" {
                depth += 1;
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            if token.kind == TokenKind::Eof {
                return false;
            }
        }
        false
    }

    /// The failure of the literal of an object that is not closed.
    ///
    /// Measured on the binary of v2.0.19: the literal that is
    /// not closed swallows the rest of the script, and the text that is
    /// named is the statement with it. The newline between the lines is a
    /// space.
    pub(super) fn the_error_of_a_literal_that_is_not_closed(&self, line: u32) -> SyntaxError {
        let end = self
            .tokens
            .iter()
            .rposition(|token| token.kind == TokenKind::Eof)
            .unwrap_or(self.tokens.len());
        let column = self
            .tokens
            .get(self.position.saturating_sub(1))
            .map(|token| token.column)
            .unwrap_or(1);
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 says "Missing "}"" and it names no text.
        let message = if self
            .dialect
            .the_literal_that_is_not_closed_names_the_statement()
        {
            format!(
                "Missing \"}}\"\n     Specifically: {}",
                the_source_with_the_newlines_as_spaces(self, self.statement_start, end)
            )
        } else {
            "Missing \"}\"".to_string()
        };
        SyntaxError {
            message,
            line,
            column,
        }
    }

    /// Whether the name of the property that is being read is a name that
    /// the script builds.
    ///
    /// Measured on the binary of v2.0.33: the name of a property may be the
    /// text that is written and the value of an expression, joined without a
    /// space between them: the `{key%var%: 1}` is the property "keyC" when
    /// the value of `var` is "C". The space between the name and the percent
    /// sign is what tells that the name is over: the `{key %var%: 1}` is the
    /// property "key" and the value of the variable `var`.
    pub(super) fn the_name_of_a_property_is_built_by_the_script(&self) -> bool {
        self.peek().kind == TokenKind::Name
            && self.tokens.get(self.position + 1).is_some_and(|token| {
                token.kind == TokenKind::Op && token.value == "%" && !token.spaced
            })
    }

    /// The literal of an object: `{a: 1, b: 2}`.
    ///
    /// Measured on the binary of v2.0.19: the literal may be
    /// written in more than one line: the property may be on the line that
    /// follows the brace that opens it, and the brace that closes it may be
    /// on a line of its own. The properties are separated by commas, and the
    /// newline is not a separator.
    pub(super) fn the_object_literal(&mut self, line: u32) -> Result<Node, SyntaxError> {
        // Measured on the binary of v2.0.19: the v2 looks for
        // the brace that closes the literal before it reads the properties of
        // it, and the literal that is not closed swallows the rest of the
        // script.
        if !self.the_object_literal_is_closed() {
            return Err(self.the_error_of_a_literal_that_is_not_closed(line));
        }
        // Measured on the binary of v2.0.19: the failures of
        // the literal are named with the line of the brace that opens it, and
        // not with the line of the property that failed.
        let open = self
            .tokens
            .get(self.position.saturating_sub(1))
            .map(|token| token.column)
            .unwrap_or(1);
        let mut items = Vec::new();
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // literal is a list of parameters, and the number of them has to be
        // even: the key of a property and its value are two, and a parameter
        // that is in blank is one. The number is checked after every
        // parameter that is not in blank.
        let mut count = 0usize;
        // The brace that opens the literal: the text that the failure of the
        // blank parameter names starts at it.
        let brace = self.position.saturating_sub(1);
        // The brace that closes the literal is the one that the operand that
        // is not there may meet, and the comma that separates the properties
        // ends the value that is being read.
        let outer_bracket = self.expected_bracket;
        let outer_comma = self.the_comma_ends_the_value;
        self.expected_bracket = Some("}");
        self.the_comma_ends_the_value = true;
        // The property may be on the line that follows the brace.
        self.skip_the_newlines_of_a_list()?;
        while !self.at_op(&["}"]) {
            // The bracket that the end of the line does not close.
            if let Some(refusal) = self.the_refusal_of_the_bracket_that_the_line_does_not_close() {
                return Err(refusal);
            }
            // The parameter that is in blank: the comma with nothing before
            // it.
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                count += 1;
                self.position += 1;
                // The property may be on the line that follows the comma.
                self.skip_the_newlines_of_a_list()?;
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses the blank at the end of the
                // list with "Blank parameter", and it names the whole
                // literal. The v2 accepts it: the `{b: 1,}` is an object of
                // one property.
                if self.at_op(&["}"]) && self.dialect.the_blank_at_the_end_of_a_list_is_refused() {
                    return Err(self.the_error_of_a_blank_parameter(line, open, brace));
                }
                continue;
            }
            // The parameter: the key of a property and its value, or a value
            // that has no name.
            let start = self.position;
            if self.dialect.the_name_of_a_property_may_be_any_text() {
                // Measured on the binary of AutoHotkey v1.1.37.02 the name of a property of the v1 is the text
                // that is written until the colon, and the quotes of a text
                // are not part of it: the `{"b": 1}` has the property "b",
                // and the `a.b` is one.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 wants the name of a property between
                // quotes: the `a := {%x%: 1}` is refused with "Quote marks are
                // required around this key." and the text that is written from
                // the percent sign on is named.
                if self
                    .dialect
                    .the_name_of_a_property_that_the_script_builds_is_refused()
                    && self.at_op(&["%"])
                {
                    return Err(SyntaxError {
                        message: format!(
                            "Quote marks are required around this key.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, start)
                        ),
                        line,
                        column: open,
                    });
                }
                // The name ends at the colon, and the comma and the brace
                // that close the list end it too (outside nested brackets).
                let mut depth = 0usize;
                while self.peek().kind != TokenKind::Eof
                    && (depth > 0 || (!self.at_op(&[":"]) && !self.at_op(&[","]) && !self.at_op(&["}"])))
                {
                    if self.at_op(&["(", "[", "{"]) {
                        depth += 1;
                    } else if self.at_op(&[")", "]", "}"]) {
                        depth = depth.saturating_sub(1);
                    }
                    self.position += 1;
                }
                if !self.at_op(&[":"]) {
                    // The value that has no name: it is one parameter, and it
                    // is evaluated and dropped.
                    count += 1;
                    self.position = start;
                    let value = match self.parse_expression() {
                        Ok(value) => value,
                        Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                    };
                    items.push(ObjectItem::Value(value));
                } else if self.position == start {
                    // Measured on the binary of AutoHotkey v1.1.37.02 the name that is not there is no property:
                    // the `a := {: 1}` is an object of no property.
                    count += 2;
                    self.position += 1;
                    let value = match self.parse_expression() {
                        Ok(value) => value,
                        Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                    };
                    items.push(ObjectItem::Value(value));
                } else {
                    // The key and the value of the property are two
                    // parameters.
                    count += 2;
                    // Measured on the binary of AutoHotkey v1.1.37.02 the key is the name when it is a name, and
                    // the value of the expression when it is not one: the
                    // `{b: 1}` has the property "b" whatever the value of b
                    // is, and the `{1 + 1: 1}` has the property "2".
                    if the_key_of_a_property_of_the_v1_is_a_name(self, start, self.position) {
                        let member = MemberName::Text(the_name_of_a_property_of_the_v1(
                            self,
                            start,
                            self.position,
                        ));
                        self.position += 1;
                        let value = match self.parse_expression() {
                            Ok(value) => value,
                            Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                        };
                        items.push(ObjectItem::Property(member, value));
                    } else {
                        // The key is the value of the expression that is
                        // written until the colon.
                        self.position = start;
                        let key = match self.parse_expression() {
                            Ok(key) => key,
                            Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                        };
                        // The expression of the key ends at the colon unless it
                        // was already consumed as a ternary inside `{ a ? b : c }`.
                        if self.at_op(&[":"]) {
                            self.position += 1;
                            let value = match self.parse_expression() {
                                Ok(value) => value,
                                Err(error) => {
                                    return Err(self.the_error_of_the_bracket(
                                        error,
                                        "}",
                                        self.tokens[brace].line,
                                    ));
                                }
                            };
                            items.push(ObjectItem::LegacyKey(key, value));
                        } else {
                            count -= 1;
                            items.push(ObjectItem::Value(key));
                        }
                    }
                }
            } else {
                // Measured on the binary of v2.0.19: the name of a
                // property may be built by the script: `{%name%: 1}` is the
                // property whose name is the value of `name`.
                if self.at_op(&["%"]) {
                    let at = self.position;
                    self.next();
                    if self.at_op(&["%"]) {
                        return Err(self.the_error_of_a_percent_inside(self.position));
                    }
                    let value = self.the_expression_of_a_dynamic_name(at, at)?;
                    if !self.at_op(&["%"]) {
                        return Err(self.the_error_of_a_missing_ending(at));
                    }
                    self.next();
                    if !self.at_op(&[":"]) {
                        return Err(SyntaxError {
                            message: self.dialect.the_refusal_of_the_object_literal().to_string(),
                            line,
                            column: open,
                        });
                    }
                    self.position += 1;
                    count += 2;
                    let member = MemberName::Dynamic(self.the_pieces_after_the_percent(value)?);
                    let value = match self.parse_expression() {
                        Ok(value) => value,
                        Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                    };
                    items.push(ObjectItem::Property(member, value));
                } else if self.the_name_of_a_property_is_built_by_the_script() {
                    // Measured on the binary of v2.0.33: the name of a
                    // property may be the text that is written and the value of
                    // an expression, joined without a space between them: the
                    // `{key%var%: 1}` is the property "keyC" when the value of
                    // `var` is "C".
                    let at_the_name = self.position;
                    let name_token = self.next();
                    let pieces =
                        self.the_pieces_of_a_dynamic_name(name_token.value.clone(), at_the_name, name_token.line)?;
                    if !self.at_op(&[":"]) {
                        return Err(SyntaxError {
                            message: "Invalid property name in object literal.".into(),
                            line,
                            column: open,
                        });
                    }
                    self.position += 1;
                    count += 2;
                    let member = MemberName::Dynamic(pieces);
                    let value = match self.parse_expression() {
                        Ok(value) => value,
                        Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                    };
                    items.push(ObjectItem::Property(member, value));
                } else {
                    // Measured on the binary of v2.0.19: the name
                    // of a property of the v2 is a name of the script, and the
                    // text that is written until the colon is the name: the
                    // `{b c: 1}` is refused with "Invalid property name in
                    // object literal.".
                    while !self.at_op(&[":"])
                        && !self.at_op(&[","])
                        && !self.at_op(&["}"])
                        && self.peek().kind != TokenKind::Eof
                    {
                        self.position += 1;
                    }
                    if !self.at_op(&[":"]) {
                        // The value that has no name: it is one parameter, and
                        // it is evaluated and dropped.
                        count += 1;
                        self.position = start;
                        let value = match self.parse_expression() {
                            Ok(value) => value,
                            Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                        };
                        items.push(ObjectItem::Value(value));
                    } else {
                        // The name of a property may be a whole number: the
                        // number with a point is not a name, because the point
                        // of it is the point of a member.
                        //
                        // Measured on the binary of v2.0.19:
                        // `{5: 1}` is an object with the property "5", and
                        // `{1.5: 1}` is refused.
                        let mut named = false;
                        let mut key_text = String::new();
                        if self.position - start == 1
                            && let Some(token) = self.tokens.get(start)
                        {
                            named = token.kind == TokenKind::Name
                                || token.kind == TokenKind::Keyword
                                || the_number_is_a_whole_one(token, self.dialect);
                            key_text = token.value.clone();
                        } else if self.dialect.is_the_v1()
                            && self.position - start == 2
                            && let (Some(sign), Some(num)) =
                                (self.tokens.get(start), self.tokens.get(start + 1))
                            && sign.kind == TokenKind::Op
                            && matches!(sign.value.as_str(), "-" | "+")
                            && the_number_is_a_whole_one(num, self.dialect)
                        {
                            named = true;
                            key_text = format!("{}{}", sign.value, num.value);
                        }
                        if !named {
                            // Measured on the binary of v2.0.19:
                            // the object that is not closed is the failure, and
                            // the name of the property that is not there is not
                            // it.
                            if let Some(token) = self.tokens.get(start)
                                && token.kind == TokenKind::Eof {
                                    return Err(self.the_error_of_a_missing_bracket(
                                        "}",
                                        token.line,
                                        token.column,
                                    ));
                                }
                            return Err(SyntaxError {
                                message: "Invalid property name in object literal.".into(),
                                line,
                                column: open,
                            });
                        }
                        count += 2;
                        let member = MemberName::Text(key_text);
                        self.position += 1;
                        let value = match self.parse_expression() {
                            Ok(value) => value,
                            Err(error) => return Err(self.the_error_of_the_bracket(error, "}", self.tokens[brace].line)),
                        };
                        items.push(ObjectItem::Property(member, value));
                    }
                }
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the number of the parameters of the literal has to be even, and
            // a number that is odd is refused with the name of the key that is
            // not there.
            if count % 2 == 1 {
                return Err(SyntaxError {
                    message: self.dialect.the_refusal_of_the_object_literal().to_string(),
                    line,
                    column: open,
                });
            }
            // Measured on the binary of v2.0.19: the
            // properties are separated by commas, and the newline is not a
            // separator: the token that is there instead of the comma is the
            // name of a property that is not there.
            self.skip_the_newlines_of_a_list()?;
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                self.position += 1;
                // The property that follows the comma may be on the line that
                // follows it.
                self.skip_the_newlines_of_a_list()?;
                // Measured on the binary of AutoHotkey v1.1.37.02 the comma that ends the list is a parameter in
                // blank, and the v1 refuses it with "Blank parameter". The v2
                // accepts it.
                if self.at_op(&["}"]) && self.dialect.the_blank_at_the_end_of_a_list_is_refused() {
                    return Err(self.the_error_of_a_blank_parameter(line, open, brace));
                }
                continue;
            }
            if !self.at_op(&["}"]) && self.peek().kind != TokenKind::Eof {
                return Err(SyntaxError {
                    message: "Invalid property name in object literal.".into(),
                    line,
                    column: open,
                });
            }
            break;
        }
        // The brace that closes the literal may be on a line of its own.
        self.skip_newlines();
        self.expected_bracket = outer_bracket;
        self.the_comma_ends_the_value = outer_comma;
        self.expect_op("}")?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // literal of an object that holds the operand that is not there is
        // the operand that is not there: the `o := {x: 1 +}` is not an object,
        // and the `IsObject(o)` is zero.
        if self
            .dialect
            .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            && items.iter().any(|item| match item {
                ObjectItem::Property(_, value) => the_operand_is_not_there(value),
                ObjectItem::LegacyKey(key, value) => {
                    the_operand_is_not_there(key) || the_operand_is_not_there(value)
                }
                ObjectItem::Value(value) => the_operand_is_not_there(value),
            })
        {
            return Ok(Node::Unset { line });
        }
        Ok(Node::ObjectLiteral { items, line })
    }

    /// The failure of the blank parameter at the end of a list.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// refuses the `{b: 1,}` with "Blank parameter", and the text that is
    /// named is the whole literal, from the brace that opens it.
    pub(super) fn the_error_of_a_blank_parameter(&self, line: u32, column: u32, brace: usize) -> SyntaxError {
        SyntaxError {
            message: format!(
                "Blank parameter\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, brace)
            ),
            line,
            column,
        }
    }

    /// One key of an index, with the star that spreads it.
    ///
    /// Measured on the binary of v2.1-alpha.39: the last key of an index may
    /// carry a star -- the `o[arr*]` gives `__Item` every item of `arr`, and
    /// the `o[0, arr*]` gives the zero and then every item of `arr` -- and a
    /// star that a comma follows is refused with "Missing operand.", the way
    /// the star of an argument of a call is.
    pub(super) fn the_key_of_an_index(&mut self) -> Result<Node, SyntaxError> {
        let outer_spread = self.the_star_spreads_the_argument;
        self.the_star_spreads_the_argument = true;
        let parsed = self.parse_expression();
        self.the_star_spreads_the_argument = outer_spread;
        let mut key = parsed?;
        if self.at_op(&["*"]) {
            let at = self.position;
            // The token after the star is the one that says whether the star
            // spreads the key: the bracket that closes the index or a comma
            // says that it does, and the test is made before the star is
            // taken.
            let after = self.the_token_after_the_newlines();
            let after_ends_the_key = matches!(
                after,
                Some(token)
                    if token.kind == TokenKind::Op
                        && (token.value == "]" || token.value == ",")
            );
            let after_is_a_comma = after
                .map(|token| token.kind == TokenKind::Op && token.value == ",")
                .unwrap_or(false);
            let star = self.next();
            if let Some(refusal) = self.the_refusal_of_the_mark_that_follows_the_star() {
                return Err(refusal);
            }
            if !after_ends_the_key || after_is_a_comma {
                return Err(SyntaxError {
                    message: format!(
                        "Missing operand.\n     Specifically: {}",
                        the_source_of_the_rest_of_the_line(self, at)
                    ),
                    line: star.line,
                    column: star.column,
                });
            }
            key = Node::Spread {
                value: Box::new(key),
                line: star.line,
            };
        }
        Ok(key)
    }

    /// Whether the `?` that follows a value asks whether the value has one,
    /// and is not the `?` of a ternary.
    ///
    /// Measured on the source of v2.1-alpha.40 (`source/script.cpp`, the case
    /// of the `?` of the infix, and `EXPR_SYMBOLS_AFTER_MAYBE` of `script.h`):
    /// the whitespace that follows the `?` is skipped, and the operator is the
    /// one of the chain that may be skipped when the character that comes next
    /// is one of `)`, `,`, `]`, `}`, `:`, `?` or the end of the expression --
    /// the end of the line is the end of the expression. A `.` that is
    /// followed by the name of a member is one of them as well (`a?.b` and
    /// `a?.%b%`), and a `.` that is followed by a number is one of them only
    /// when no `:` follows in the same sub-expression, so that the `a?.123:b`
    /// stays a ternary. The `(` and the `[` are not among them: the `1?(2):5`
    /// is a ternary, and the `f?(2)` is refused with "Unexpected "?".
    pub(super) fn the_question_mark_asks_whether_there_is_a_value(&self) -> bool {
        // Measured on the test suite of KeySharp (the corpus scripts
        // `op-null-assign.ahk` and `class-ownprops.ahk`) and on the notes of
        // v2.1-alpha: the `?` that is glued to the `.` asks whether the left
        // side has a value, and the chain is the absent value when it has
        // none. The `(` and the `[` are not among them: measured on the
        // binary of v2.1-alpha.39, the `1?(2):5` is a ternary and the `f?(2)`
        // is refused with `Unexpected "?"`. The `??` that follows the mark
        // is one of them as well, the newlines being skipped.
        let glued = self.tokens.get(self.position + 1).is_some_and(|token| {
            token.kind == TokenKind::Op
                && token.value == "."
                && !token.spaced
                && (!self.peek().spaced
                    || self
                        .position
                        .checked_sub(1)
                        .and_then(|p| self.tokens.get(p))
                        .is_some_and(|prev| prev.kind == TokenKind::Newline))
        });
        if glued {
            return true;
        }
        let mut at = self.position + 1;
        while self
            .tokens
            .get(at)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            at += 1;
        }
        self.tokens
            .get(at)
            .is_some_and(|token| token.kind == TokenKind::Op && token.value == "??")
    }

    /// The `[...]` and the `as` that may follow a value.
    ///
    /// The assignment is a suffix too, when the value is an expression: the
    /// assignment of v2 is an expression, and `(x := 1)` is a value.
    ///
    /// The command of v2 is a call whose name is at the start of a line, and
    /// the `command` says that the parser is there: a member that is
    /// followed by a space and a parenthesis is a command of v2, and the
    /// parenthesis is one parameter of it.
    pub(super) fn parse_suffixes(
        &mut self,
        target: Node,
        assignment: bool,
        command: bool,
    ) -> Result<Node, SyntaxError> {
        let mut node = target;
        loop {
            // Measured on the source of v2.1-alpha.40 (`source/script.cpp`, the
            // case of the `?` of the infix, and `EXPR_SYMBOLS_AFTER_MAYBE` of
            // `script.h`): the `?` that follows a value asks whether the value
            // has one -- the chain that may be skipped -- when the character
            // that follows it, the whitespace being skipped, is one of `)`,
            // `,`, `]`, `}`, `:`, `?` or the end of the expression, and when a
            // `.` that names a member follows it. The `(` and the `[` are not
            // among them: the `1?(2):5` is a ternary, and the `f?(2)` is
            // refused with "Unexpected "?"" -- measured on the binary of
            // v2.1-alpha.39.
            //
            // The node of the value that may be absent is the same node that
            // `(v?)` makes: the read of a name that has no value is the absent
            // value, and not a failure.
            if self.dialect.policy().parser.the_chain_may_be_skipped
                && self.at_op(&["?"])
                && self.the_question_mark_asks_whether_there_is_a_value()
            {
                let line = node.line();
                self.next();
                node = Node::Maybe {
                    value: Box::new(node),
                    from_a_group: self.the_value_came_from_a_group,
                    line,
                };
                self.the_value_came_from_a_group = false;
                continue;
            }
            // A suffix makes the value an access, and the parenthesis that
            // held the value before it does not make it a group any more.
            self.the_value_came_from_a_group = false;
            // Measured on the binary of v2.0.19: the
            // parenthesis that is not spaced after a value is the list of the
            // arguments of the call of that value -- `(f)(2, 3)`, `(o)(7)` and
            // `(m["a"])("hi")` are all calls of a value.
            //
            // Measured on the binaries of v1.1.37.02 and of the v1-H: the v1
            // reads that parenthesis after an index as the call of a method
            // whose name is the key -- `x[y](prms)`, and `x[](prms)` is the
            // call of a method whose name is the empty text -- and refuses a
            // key that is not the only one, a literal of an array and a
            // literal of an object (`source/script.cpp:13320-13327`). After
            // any other value the parenthesis is the implicit concatenation
            // of the text of the value with the first argument.
            if self.at_op(&["("]) && !self.peek().spaced {
                let line = node.line();
                self.next();
                let arguments = self.parse_arguments()?;
                self.expect_op(")")?;
                node = if let Node::DynamicName { pieces, .. } = node {
                    Node::CallDynamic {
                        name: pieces,
                        arguments,
                        line,
                    }
                } else if self.dialect.is_the_v1() {
                    match node {
                        Node::Index {
                            target,
                            index,
                            also,
                            ..
                        } => {
                            if !also.is_empty() {
                                return Err(self.the_refusal_of_a_method_call_syntax());
                            }
                            if self
                                .dialect
                                .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
                                && (the_operand_is_not_there(&target)
                                    || the_operand_is_not_there(&index)
                                    || arguments.iter().any(the_operand_is_not_there))
                            {
                                Node::Unset { line }
                            } else {
                                Node::MethodCallByKey {
                                    target,
                                    key: index,
                                    arguments,
                                    line,
                                }
                            }
                        }
                        Node::ArrayLiteral { .. } | Node::ObjectLiteral { .. } => {
                            return Err(self.the_refusal_of_a_method_call_syntax());
                        }
                        other => self.the_concat_call(other, arguments, line),
                    }
                } else {
                    Node::CallValue {
                        target: Box::new(node),
                        arguments,
                        line,
                    }
                };
                continue;
            }
            if self.at_op(&["["]) {
                let line = node.line();
                // The bracket that opens the index: the line of the refusal of
                // the index that is not closed is its line.
                let open_line = self.peek().line;
                self.the_open_of_a_bracket = self.position;
                self.position += 1;
                // Measured on the binary of v1.1.37.02: the bracket that closes
                // the index ends the value that is being read, the way the
                // bracket of a list does -- the `x := a["a"+]` is a script
                // that loads, and the value of it is the empty text, whatever
                // the item holds and whatever the key would answer. The comma
                // that separates the parameters of the index ends it as well:
                // the `x := a[1+, 2]` loads.
                let outer_bracket = self.expected_bracket;
                let outer_comma = self.the_comma_ends_the_value;
                if self
                    .dialect
                    .the_operand_that_is_not_there_is_not_refused()
                {
                    self.expected_bracket = Some("]");
                    self.the_comma_ends_the_value = true;
                }
                // The `Struct` of the AHK_H asks for an address with the
                // empty key: `pt[]` and `MyStruct[""]` are the address of
                // the structure, and `pt[]:={x:10,y:20}` writes its fields.
                // In v2 / v2.1, empty brackets `match[]` invoke `__Item` with
                // no arguments (e.g. `RegExMatchInfo.__Item[]` -> full match).
                let index = if self.at_op(&["]"])
                    && (self.dialect.policy().runtime.carries_the_struct_instance || self.dialect.is_the_v1())
                {
                    // The bracket that closes stays for the code below, the
                    // one that closes every index.
                    let line = self.peek().line;
                    Node::Literal {
                        value: LiteralValue::Text("".into()),
                        line,
                    }
                } else if self.at_op(&["]", ","]) {
                    let line = self.peek().line;
                    Node::Unset { line }
                } else {
                    self.the_key_of_an_index()?
                };
                // Measured on the binary of v2.0.19: the item
                // may carry more than one parameter -- `obj[a, b]` -- and the
                // commas separate them. The first one is the `index`, and the
                // rest are the `also` of the node.
                let mut also = Vec::new();
                loop {
                    self.skip_newlines();
                    if !self.at_op(&[","]) {
                        break;
                    }
                    let comma_line = self.peek().line;
                    self.position += 1;
                    self.skip_newlines();
                    if self.at_op(&["]", ","]) {
                        also.push(Node::Unset { line: comma_line });
                        continue;
                    }
                    let item = self.the_key_of_an_index()?;
                    also.push(item);
                }
                self.expected_bracket = outer_bracket;
                self.the_comma_ends_the_value = outer_comma;
                // The index may be written in more than one line.
                self.skip_newlines();
                self.expect_op("]").map_err(|error| {
                    self.the_error_with_the_line_of_the_open_bracket(error, open_line)
                })?;
                node = Node::Index {
                    target: Box::new(node),
                    index: Box::new(index),
                    also,
                    line,
                };
                continue;
            }
            if self.the_next_line_begins_with_member_dot() {
                self.skip_newlines();
            }
            if self.at_member_dot() {
                let at_the_dot = self.position;
                let dot = self.next();
                // Measured on the binary of v1.1.37.02: `fn.("Legacy Call")`
                // invokes a callable object without naming `Call` (whereas
                // v2.0.33 refuses `.("a")` with "Syntax error.").
                if self.dialect.is_the_v1() && self.at_op(&["("]) {
                    self.next();
                    let arguments = self.parse_arguments()?;
                    self.expect_op(")")?;
                    self.the_method_of_the_v1_is_recorded(&arguments, at_the_dot);
                    node = Node::CallValue {
                        target: Box::new(node),
                        arguments,
                        line: dot.line,
                    };
                    continue;
                }
                // Measured on the binary of v2.0.19: the name
                // of the member may be built by the script: `m.%x%` is the
                // member whose name is the value of `x`, and `m.%x%()` is
                // the method whose name is the value of `x`.
                if self.at_op(&["%"]) {
                    let open = self.position;
                    // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses the point of the operand
                    // before it reads the name: the `x := a.%b%` is refused
                    // with the point.
                    if let Some(refusal) = self.the_refusal_of_the_point_of_the_operand(open) {
                        return Err(refusal);
                    }
                    self.next();
                    if self.at_op(&["%"]) {
                        return Err(self.the_error_of_a_percent_inside(self.position));
                    }
                    let value = self.the_expression_of_a_dynamic_name(open, open)?;
                    // Measured on the test suite of KeySharp (the corpus script
                    // `assign-unset.ahk`) and on the notes of v2.1-alpha: the
                    // `?` before the percent that closes the name marks the name
                    // as one that may be absent, and the parser reads it as the
                    // value that may be absent -- `o.%n?%` is the member whose
                    // name the value of `n` builds when `n` has one -- so the
                    // mark is taken off here and the access is wrapped.
                    // The mark stays on the piece of the name: the runtime
                    // reads it there, so a piece with no value skips the
                    // access instead of building a name and asking the
                    // default property for it (alpha.34). The access itself
                    // is wrapped below, the way it was before.
                    let maybe = self.dialect.policy().parser.the_chain_may_be_skipped
                        && matches!(value, Node::Maybe { .. });
                    // Measured on the binaries of v2.0.33 and of v2.1-alpha.39:
                    // the name of a member that the script builds is the whole
                    // expression between the two percent signs -- a call too,
                    // `o.%f(1, 2)%`, and a percent sign inside a text of it
                    // does not close it -- so the closing sign is the one the
                    // parser reaches, and the scan of the operand of the v1 is
                    // not used there. The v1 keeps the rule of its operand.
                    if !self.the_percent_sign_closes_the_piece(open) {
                        return Err(self.the_error_of_a_missing_ending(open));
                    }
                    self.next();
                    let pieces = self.the_pieces_after_the_percent(value)?;
                    let name = MemberName::Dynamic(pieces);
                    let built = if self.at_op(&["("]) {
                        self.next();
                        let arguments = self.parse_arguments()?;
                        self.expect_op(")")?;
                        self.the_method_of_the_v1_is_recorded(&arguments, at_the_dot);
                        self.the_method_call(node, name, arguments, dot.line)
                    } else {
                        Node::Property {
                            target: Box::new(node),
                            name,
                            line: dot.line,
                        }
                    };
                    let line = built.line();
                    // The name that may be absent wraps the access: the read of
                    // a name that has no value is the absent value, and the
                    // member and the parameters of the call are not read.
                    node = if maybe {
                        Node::Maybe {
                            value: Box::new(built),
                            from_a_group: false,
                            line,
                        }
                    } else {
                        built
                    };
                    continue;
                }
                let name = self.next();
                // Measured on the binary of AutoHotkey v1.1.37.02 the single quote is not a text in the v1, and
                // the symbol that begins with it is an illegal character in
                // an expression.
                if self.dialect.the_single_quote_is_not_a_text()
                    && the_symbol_begins_with_the_illegal_quote(&name)
                {
                    return Err(self.the_error_of_the_illegal_character(self.position - 1, true));
                }
                // Measured on the binary of AutoHotkey v2.0.19:
                // the name of a member may not be a text: the `a.'b'` is
                // refused with "Illegal character in expression." and the text
                // is named as it was written.
                //
                // The v1 reads the single quote as a symbol and refuses it
                // above, and the double quote is a text that the v1 refuses
                // with "This character is not allowed here." and the rest of
                // the line, from the quote: the `x := a."b" + 1` names
                // `"b" + 1`.
                if name.kind == TokenKind::String {
                    // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses the point of the operand
                    // before it refuses the text of the member: the
                    // `x := a."b"%c` is refused with the point.
                    if let Some(refusal) = self.the_refusal_of_the_point_of_the_operand(at_the_dot)
                    {
                        return Err(refusal);
                    }
                    if let Some(refusal) = self.dialect.the_refusal_of_the_text_of_a_member(
                        &the_source_of_the_rest_of_the_line(self, self.position - 1),
                    ) {
                        return Err(self.error(refusal));
                    }
                    if !self.dialect.the_single_quote_is_not_a_text() {
                        return Err(
                            self.the_error_of_the_illegal_character(self.position - 1, true)
                        );
                    }
                }
                // The member of v2 may be a number: the name of the
                // property is the text of the number, and `1.5.2` asks for
                // the property "2" of the float.
                if name.kind != TokenKind::Name
                    && name.kind != TokenKind::Keyword
                    && name.kind != TokenKind::Number
                {
                    // Measured on the binary of AutoHotkey v1.1.37.02 on
                    // 2026-11-27: the point of a member that reaches into
                    // nothing is a complaint of its own, and the text that it
                    // names is the rest of the line, from the point: the
                    // `x := a.` is refused with "Ambiguous or invalid use of
                    // "."." and the point, and the `x := a. + 1` with the
                    // point and the operator that comes after it.
                    if let Some(refusal) = self.dialect.the_refusal_of_the_point_of_an_operand(
                        &the_source_of_the_rest_of_the_line(self, at_the_dot),
                    ) {
                        return Err(SyntaxError {
                            message: refusal,
                            line: dot.line,
                            column: dot.column,
                        });
                    }
                    // Measured on the binary of v2.0.19: the
                    // dot that reaches into nothing is a "Syntax error." and
                    // the rest of the line, from the dot.
                    return Err(SyntaxError {
                        message: format!(
                            "Syntax error.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, at_the_dot)
                        ),
                        line: dot.line,
                        column: dot.column,
                    });
                }
                // The implicit `AHK` module of the v2.1: a built-in reached
                // as `AHK.Name` is the built-in itself. The member syntax
                // would otherwise make an object and pass it as the first
                // parameter, which is not what a module name means.
                let module_prefix = match &node {
                    Node::Var { name, .. } => Some(name.clone()),
                    _ => None,
                };
                let is_a_module = module_prefix.as_deref().is_some_and(|prefix| {
                    (self.dialect.policy().runtime.an_implicit_ahk_module_is_carried
                        && prefix.eq_ignore_ascii_case("AHK"))
                        || crate::modules::carries(prefix)
                });
                if is_a_module && name.kind == TokenKind::Name {
                    let wanted = if module_prefix
                        .as_deref()
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("AHK"))
                    {
                        name.value.clone()
                    } else {
                        format!("{}.{}", module_prefix.unwrap_or_default(), name.value)
                    };
                    if self.at_op(&["("]) && !self.peek().spaced {
                        self.next();
                        let arguments = self.parse_arguments()?;
                        self.expect_op(")")?;
                        self.the_call_of_the_v2_is_recorded(&wanted, &arguments, dot.line);
                        node = Node::Call {
                            name: wanted,
                            arguments,
                            line: dot.line,
                        };
                        continue;
                    }
                    node = Node::Var {
                        name: wanted,
                        line: dot.line,
                    };
                    continue;
                }
                // A member with parentheses is a method, and a member
                // without them is a property.
                //
                // Measured on the binary of v2.0.19: the name
                // of the member may be built by the script, and the text
                // that is written is the first piece of it.
                let member = if self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
                    let at_the_name = self.position - 1;
                    MemberName::Dynamic(self.the_pieces_of_a_dynamic_name(
                        name.value,
                        at_the_name,
                        name.line,
                    )?)
                } else {
                    MemberName::Text(name.value)
                };
                if self.at_op(&["("]) && !self.peek().spaced {
                    self.next();
                    let arguments = self.parse_arguments()?;
                    self.expect_op(")")?;
                    self.the_method_of_the_v1_is_recorded(&arguments, at_the_dot);
                    node = self.the_method_call(node, member, arguments, dot.line);
                    continue;
                }
                // Measured on the binary of v2.0.19: the
                // parenthesis that is spaced is not the list of the
                // arguments of the call. A member at the start of a line
                // that is followed by a space and a parenthesis is a command
                // of v2, and the parenthesis is one parameter of it; in an
                // expression the parenthesis is the value that follows the
                // member, and the concatenation of v2 takes the two.
                if self.at_op(&["("]) && self.peek().spaced && command {
                    let arguments = self.the_parameters_of_a_command()?;
                    return Ok(self.the_method_call(node, member, arguments, dot.line));
                }
                node = Node::Property {
                    target: Box::new(node),
                    name: member,
                    line: dot.line,
                };
                continue;
            }
            if self.at_keyword(&["as"]) {
                // Measured on the binary of v2.0.19: v2 has no
                // cast, and the word `as` is a reserved word that is not
                // wanted there. The text that is named is the rest of the
                // line, from the word.
                let at = self.position;
                return Err(self.error(format!(
                    "Unexpected reserved word.\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, at)
                )));
            }
            let is_postfix_inc = self.at_op(&["++", "--"])
                && (!self.peek().spaced
                    || !self.dialect.the_space_separates_the_increment()
                    || !self.dialect.is_the_v1());
            if is_postfix_inc {
                // Measured on the binary of v2.0.19: the
                // operator that comes after the value is the increment, and
                // it binds to the value that is before it.
                let operator = self.next();
                let op = if operator.value == "++" {
                    UnaryOp::PostIncrement
                } else {
                    UnaryOp::PostDecrement
                };
                let line = node.line();
                // The increment of a value that cannot be written is refused
                // at the load, and the source of the operator is named.
                //
                // Measured on the binary of v1.1.37.02: the v1 does not refuse
                // it. The operand that is not a variable is not written, and
                // the value of the expression is the empty text -- the
                // `x := "a"++`, the `x := "a"--`, the `x := ("a")++`, the
                // `x := f()++` and the `x := a["a"++]` are scripts that run and
                // answer the empty text (`source/script_expression.cpp`, the
                // four increments: "the target isn't a var.  Fall through to
                // below to yield blank result").
                if the_increment_of_the_value_is_refused(self.dialect, &node) {
                    return Err(self.error(format!(
                        "Invalid assignment.\n     Specifically: {}",
                        the_source_of_the_tokens(self, self.position - 1, self.position)
                    )));
                }
                node = if the_increment_of_the_value_is_the_operand_that_is_not_there(
                    self.dialect, &node,
                ) {
                    // The operand that is not a literal and that cannot be
                    // written is the operand that is not there: the value of
                    // the expression is the empty text, and the operation that
                    // holds it is the empty text as well -- the
                    // `x := 1 + f()++` and the `x := f()++ + 1` answer the
                    // empty text.
                    Node::Unset { line }
                } else {
                    Node::Unary {
                        op,
                        operand: Box::new(node),
                        line,
                    }
                };
                continue;
            }
            if assignment
                && (self.dialect.is_the_v1() || the_value_can_be_written(&node))
                && self.peek().kind == TokenKind::Newline
                && !self.the_next_line_begins_with_a_comma()
            {
                let mut look = self.position;
                while self
                    .tokens
                    .get(look)
                    .is_some_and(|t| t.kind == TokenKind::Newline)
                {
                    look += 1;
                }
                if self
                    .tokens
                    .get(look)
                    .is_some_and(|t| t.kind == TokenKind::Op && the_assignment_operator(&t.value).is_some())
                {
                    self.skip_newlines();
                }
            }
            if assignment && self.at_an_assignment_operator() {
                return self.parse_the_assignment(node, true);
            }
            break;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // property and the item of the operand that is not there are the
        // operand that is not there: the `f(1 +).y` is the empty text, and so
        // is the `f(1 +)[1]`. The item of the list of a line that collapses
        // keeps the shape instead: the collapse reads the target of the
        // statement in the place of the operand that is not there, and the
        // `a[1 +]` of such a line is `a[x + 1]`.
        if self
            .dialect
            .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            && !self.in_the_items_of_the_list_of_the_v1
            && the_operand_is_not_there(&node)
        {
            return Ok(Node::Unset { line: node.line() });
        }
        Ok(node)
    }

    /// The call of a method, and the value that holds it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// method that takes the operand that is not there is the operand that is
    /// not there, and so is the method of it: the `o.Method(1 +)` is the
    /// empty text.
    pub(super) fn the_method_call(
        &mut self,
        target: Node,
        name: MemberName,
        arguments: Vec<Node>,
        line: u32,
    ) -> Node {
        if self
            .dialect
            .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            && (the_operand_is_not_there(&target) || arguments.iter().any(the_operand_is_not_there))
        {
            return Node::Unset { line };
        }
        Node::MethodCall {
            target: Box::new(target),
            name,
            arguments,
            line,
        }
    }

    /// The implicit concatenation of the v1: the parenthesis that is not
    /// spaced after a value is the text of the value with the first
    /// argument, and every argument is read.
    ///
    /// Measured on the binaries of v1.1.37.02 and of the v1-H:
    /// `StrLen("abc")(5)` is `"35"`, `StrLen("abc")("x", "y")` is `"3x"`
    /// with the second argument read, and a parenthesis with no argument
    /// makes the whole expression the operand that is not there -- as does
    /// an argument that is one.
    pub(super) fn the_concat_call(&mut self, target: Node, arguments: Vec<Node>, line: u32) -> Node {
        if arguments.is_empty() {
            return Node::Unset { line };
        }
        if self
            .dialect
            .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            && (the_operand_is_not_there(&target) || arguments.iter().any(the_operand_is_not_there))
        {
            return Node::Unset { line };
        }
        Node::ConcatCall {
            target: Box::new(target),
            arguments,
            line,
        }
    }

    /// The refusal of the v1 for a method call whose name is not a key
    /// alone: `x[y, z](prms)`, `[y, z](prms)` and `{…}(prms)` are refused
    /// at the load (`source/script.cpp:13320-13327`).
    ///
    /// Measured on the binary of v1.1.37.02 through the probe launcher: the
    /// text runs from the bracket that opens the name to the end of the
    /// expression -- `Unsupported method call syntax.\n     Specifically:
    /// [1, 2](3) "`n"` -- and the tree named it to the end of the line.
    pub(super) fn the_refusal_of_a_method_call_syntax(&self) -> SyntaxError {
        let at = self
            .the_open_of_a_bracket
            .min(self.tokens.len().saturating_sub(1));
        let token = self.tokens.get(at);
        let end = the_end_of_the_expression_of_a_method_call(self, self.position, self.blocks);
        SyntaxError {
            message: format!(
                "Unsupported method call syntax.\n     Specifically: {}",
                the_source_of_the_refusal_of_a_method_call(self, at, end.max(at))
            ),
            line: token.map(|token| token.line).unwrap_or(0),
            column: token.map(|token| token.column).unwrap_or(0),
        }
    }

    /// The operator of an assignment that comes after the token.
    ///
    /// Measured on the binary of v2.0.19: the number that is
    /// the left side of an assignment is refused at the parse by the plain
    /// assignment, and the compound operators refuse it later, with the
    /// operator and the value.
    pub(super) fn the_assignment_operator_after_the_number(&self) -> Option<String> {
        let token = self.tokens.get(self.position + 1)?;
        if token.kind != TokenKind::Op {
            return None;
        }
        the_assignment_operator(&token.value).map(|_| token.value.clone())
    }

    /// Whether the comma that comes after the number is there.
    ///
    /// Measured on the binary of v2.0.19: the number that is
    /// at the start of a statement and that is followed by a comma is a call
    /// of v2 that is not written: the name of it is the number, and the
    /// comma is not the space that a call wants.
    pub(super) fn the_comma_is_after_the_number(&self) -> bool {
        self.tokens
            .get(self.position + 1)
            .map(|token| token.kind == TokenKind::Op && token.value == ",")
            .unwrap_or(false)
    }

    /// Whether the operator of an increment comes after the name.
    ///
    /// Measured on the binary of v2.0.19: the space is what
    /// tells the operator of the increment apart from the concat: `x++` is
    /// the increment of `x`, and `x ++` is a call of `x`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no call without parentheses, and the space does not separate the
    /// operator: the `x ++` is the increment of `x`.
    pub(super) fn the_postfix_increment_is_next(&self) -> bool {
        let Some(token) = self.tokens.get(self.position + 1) else {
            return false;
        };
        token.kind == TokenKind::Op
            && matches!(token.value.as_str(), "++" | "--")
            && (!self.dialect.the_space_separates_the_increment() || !token.spaced)
    }

    /// The record of an assignment, for the check of the classes.
    ///
    /// The name of a class is a name of the script, and it may not be the
    /// output variable of an assignment. The check waits for the end of
    /// the parse: the class may be declared further down.
    pub(super) fn the_assignment_is_recorded(
        &mut self,
        name: &str,
        op: AssignOp,
        line: u32,
        column: u32,
        the_output_variable: bool,
    ) {
        let Some(list) = self.assignments.last_mut() else {
            return;
        };
        list.push(Assignment {
            name: name.to_string(),
            op,
            line,
            column,
            the_output_variable,
        });
    }

    /// The value of an assignment that is not there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `y :=` writes the empty text, and the line that comes is a statement
    /// of its own: the `y :=` with a `3 + 4` under it is a line that holds
    /// no action. The v1 also accepts an assignment with no right-hand value
    /// immediately before a comma in a comma-chained multi-statement line
    /// (`var := , eVar := 1`, `, eVar5 := , eVar6 := 2`). The v2 continues
    /// the assignment on the line that comes.
    pub(super) fn the_empty_value_of_an_assignment(&mut self) -> Option<Node> {
        if !self.dialect.the_assignment_may_have_no_value() {
            return None;
        }
        if !matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof)
            && !self.at_op(&[","])
        {
            return None;
        }
        let line = self.peek().line;
        Some(Node::Literal {
            value: LiteralValue::Text("".into()),
            line,
        })
    }

    /// Whether the token is the operator of an assignment.
    pub(super) fn at_an_assignment_operator(&self) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Op && the_assignment_operator(&token.value).is_some()
    }

    /// Whether the name of the statement is followed by the chain of the v2.1.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: the `?` that is
    /// glued to the `.` or the `[` makes the name one of the left sides of an
    /// assignment -- `o?.p := v` -- and the write of it is skipped when `o` has
    /// no value.
    pub(super) fn the_maybe_chain_starts_here(&self) -> bool {
        self.dialect.policy().parser.the_chain_may_be_skipped
            && self.at_op(&["?"])
            && !self.peek().spaced
            && self
                .tokens
                .get(self.position + 1)
                .map(|token| {
                    token.kind == TokenKind::Op && matches!(token.value.as_str(), "." | "[")
                })
                .unwrap_or(false)
    }

    /// The refusal of a compound assignment whose operand on the right is the
    /// keyword `unset`.
    ///
    /// Measured on the binary of v2.1-alpha.39: the `:=` and the `??=` take
    /// an `unset` on their right, and every other operator of an assignment
    /// refuses it at the load.
    pub(super) fn the_unset_operand_of_a_compound_assignment(
        &self,
        op: AssignOp,
        value: &Node,
        operator: &Token,
    ) -> Result<(), SyntaxError> {
        if self.dialect.policy().runtime.an_operator_refuses_the_unset_operand
            && !matches!(op, AssignOp::Set | AssignOp::CoalesceSet)
            && the_node_is_the_unset_keyword(value)
        {
            return Err(SyntaxError {
                message: "This operator's right operand must not be unset.".to_string(),
                line: operator.line,
                column: operator.column,
            });
        }
        Ok(())
    }

    /// The assignment of a value, when the value is an expression.
    ///
    /// The left side is a variable, a property or an item, and the value of
    #[allow(clippy::too_many_arguments)]
    pub(super) fn assign_preincrement_target(
        &mut self,
        inc_op: UnaryOp,
        operand: Box<Node>,
        inc_line: u32,
        op: AssignOp,
        value: Node,
        line: u32,
        column: u32,
        the_output_variable: bool,
        start: usize,
        end: usize,
        operator_str: &str,
    ) -> Result<Node, SyntaxError> {
        let assigned = match *operand.clone() {
            Node::Var { name, .. } => {
                self.the_assignment_is_recorded(
                    &name,
                    op,
                    line,
                    column,
                    the_output_variable && !self.in_the_legacy_list,
                );
                Node::Assign {
                    name,
                    op,
                    value: Box::new(value),
                    line,
                }
            }
            Node::DynamicName { pieces, .. } => Node::AssignDynamic {
                name: pieces,
                op,
                value: Box::new(value),
                line,
            },
            Node::Property { target, name, .. } => Node::AssignProperty {
                target,
                name,
                op,
                value: Box::new(value),
                line,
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
                line,
            },
            _ => {
                return Err(SyntaxError {
                    message: format!(
                        "Invalid assignment.\n     Specifically: {} {}",
                        operator_str,
                        the_source_of_the_tokens(self, start, end)
                    ),
                    line,
                    column,
                });
            }
        };
        Ok(Node::Group {
            items: vec![
                Node::Unary {
                    op: inc_op,
                    operand,
                    line: inc_line,
                },
                assigned,
            ],
            line,
        })
    }

    /// the assignment is the value that was written.
    /// Whether the next two tokens begin a plain identifier chained assignment
    /// (`name := ...`), so `parse_the_assignment` can consume chains iteratively
    /// without recursing through `parse_expression` -> `parse_primary`.
    pub(super) fn at_plain_chained_assignment(&self) -> bool {
        let Some(tok) = self.tokens.get(self.position) else {
            return false;
        };
        if tok.kind != TokenKind::Name || tok.value.is_empty() || tok.value.len() > 253 {
            return false;
        }
        if !tok.value.bytes().enumerate().all(|(i, b)| {
            b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit())
        }) {
            return false;
        }
        if tok.value.eq_ignore_ascii_case("isset")
            || tok.value.eq_ignore_ascii_case("unset")
            || tok.value.eq_ignore_ascii_case("new")
            || tok.value.eq_ignore_ascii_case("base")
            || tok.value.eq_ignore_ascii_case("this")
            || tok.value.eq_ignore_ascii_case("super")
            || tok.value.eq_ignore_ascii_case("true")
            || tok.value.eq_ignore_ascii_case("false")
        {
            return false;
        }
        self.tokens.get(self.position + 1).is_some_and(|next| {
            next.kind == TokenKind::Op && the_assignment_operator(&next.value).is_some()
        })
    }

    pub(super) fn parse_the_assignment(
        &mut self,
        target: Node,
        the_output_variable: bool,
    ) -> Result<Node, SyntaxError> {
        let mut chain: Vec<(Node, Token, AssignOp, bool, usize)> = Vec::new();
        let mut cur_target = target;
        let mut cur_out = the_output_variable;
        let mut value = loop {
            let operator = self.next();
            let Some(op) = the_assignment_operator(&operator.value) else {
                return Err(SyntaxError {
                    message: format!("expected an assignment operator after {:?}", operator.value),
                    line: operator.line,
                    column: operator.column,
                });
            };
            if self.dialect.is_the_v1()
                && self.peek().kind == TokenKind::Newline
                && self.the_next_line_is_a_continuation_line_of_the_v1(self.position)
            {
                self.skip_newlines();
            }
            if self.dialect.is_the_v1()
                && self.at_op(&["%"])
                && self.tokens.get(self.position + 1).is_some_and(|next| {
                    next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
                })
            {
                self.next();
            }
            let start = self.position;
            chain.push((cur_target, operator, op, cur_out, start));
            if let Some(empty) = self.the_empty_value_of_an_assignment() {
                break empty;
            }
            // Measured on the binary of v1.1.37.02: the assignment whose
            // right side opens with another assignment operator has no
            // target: the `x := := 5` evaluates the five, writes it
            // nowhere, and leaves x empty.
            if self.dialect.policy().parser.assign_with_equal
                && (self.at_an_assignment_operator() || self.at_op(&["="]))
            {
                cur_target = Node::Var {
                    name: String::new(),
                    line: self.peek().line,
                };
                cur_out = false;
                continue;
            }
            if self.at_plain_chained_assignment() {
                let name_tok = self.next();
                cur_target = Node::Var {
                    name: name_tok.value,
                    line: name_tok.line,
                };
                cur_out = true;
                continue;
            }
            break self.parse_expression()?;
        };
        let end = self.position;
        for (target, operator, op, the_output_variable, start) in chain.into_iter().rev() {
            value = self.finish_the_assignment(
                target,
                operator,
                op,
                the_output_variable,
                start,
                end,
                value,
            )?;
        }
        Ok(value)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_the_assignment(
        &mut self,
        target: Node,
        operator: Token,
        op: AssignOp,
        the_output_variable: bool,
        start: usize,
        end: usize,
        value: Node,
    ) -> Result<Node, SyntaxError> {
        self.the_unset_operand_of_a_compound_assignment(op, &value, &operator)?;
        let line = target.line();
        Ok(match target {
            Node::Var { name, .. } => {
                self.the_assignment_is_recorded(
                    &name,
                    op,
                    line,
                    operator.column,
                    the_output_variable && !self.in_the_legacy_list,
                );
                Node::Assign {
                    name,
                    op,
                    value: Box::new(value),
                    line,
                }
            }
            Node::Property { target, name, .. } => Node::AssignProperty {
                target,
                name,
                op,
                value: Box::new(value),
                line,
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
                line,
            },
            Node::DynamicName { pieces, .. } => Node::AssignDynamic {
                name: pieces,
                op,
                value: Box::new(value),
                line,
            },
            Node::Call { .. }
            | Node::MethodCall { .. }
            | Node::CallValue { .. }
            | Node::ConcatCall { .. }
            | Node::MethodCallByKey { .. }
                if self.dialect.policy().parser.assign_with_equal =>
            {
                Node::AssignCall {
                    call: Box::new(target),
                    op,
                    value: Box::new(value),
                    line,
                }
            }
            Node::Assign {
                name,
                op: first_op,
                value: first_value,
                line: first_line,
            } => Node::Group {
                items: vec![
                    Node::Assign {
                        name: name.clone(),
                        op: first_op,
                        value: first_value,
                        line: first_line,
                    },
                    Node::Assign {
                        name,
                        op,
                        value: Box::new(value),
                        line,
                    },
                ],
                line,
            },
            Node::AssignDynamic {
                name,
                op: first_op,
                value: first_value,
                line: first_line,
            } => Node::Group {
                items: vec![
                    Node::AssignDynamic {
                        name: name.clone(),
                        op: first_op,
                        value: first_value,
                        line: first_line,
                    },
                    Node::AssignDynamic {
                        name,
                        op,
                        value: Box::new(value),
                        line,
                    },
                ],
                line,
            },
            Node::Unary {
                op: inc_op @ (UnaryOp::PreIncrement | UnaryOp::PreDecrement),
                operand,
                line: inc_line,
            } => self.assign_preincrement_target(
                inc_op,
                operand,
                inc_line,
                op,
                value,
                line,
                operator.column,
                the_output_variable,
                start,
                end,
                &operator.value,
            )?,
            Node::Group { mut items, .. }
                if items.len() == 1
                    && matches!(
                        &items[0],
                        Node::Var { .. }
                            | Node::DynamicName { .. }
                            | Node::Property { .. }
                            | Node::Index { .. }
                            | Node::Assign { .. }
                            | Node::AssignDynamic { .. }
                            | Node::Unary {
                                op: UnaryOp::PreIncrement | UnaryOp::PreDecrement,
                                ..
                            }
                    ) =>
            {
                let inner = items.remove(0);
                match inner {
                    Node::Unary {
                        op: inc_op,
                        operand,
                        line: inc_line,
                    } => self.assign_preincrement_target(
                        inc_op,
                        operand,
                        inc_line,
                        op,
                        value,
                        line,
                        operator.column,
                        the_output_variable,
                        start,
                        end,
                        &operator.value,
                    )?,
                    Node::Var { name, .. } => {
                        self.the_assignment_is_recorded(
                            &name,
                            op,
                            line,
                            operator.column,
                            the_output_variable && !self.in_the_legacy_list,
                        );
                        Node::Assign {
                            name,
                            op,
                            value: Box::new(value),
                            line,
                        }
                    }
                    Node::DynamicName { pieces, .. } => Node::AssignDynamic {
                        name: pieces,
                        op,
                        value: Box::new(value),
                        line,
                    },
                    Node::Property { target, name, .. } => Node::AssignProperty {
                        target,
                        name,
                        op,
                        value: Box::new(value),
                        line,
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
                        line,
                    },
                    Node::Assign {
                        name,
                        op: first_op,
                        value: first_value,
                        line: first_line,
                    } => Node::Group {
                        items: vec![
                            Node::Assign {
                                name: name.clone(),
                                op: first_op,
                                value: first_value,
                                line: first_line,
                            },
                            Node::Assign {
                                name,
                                op,
                                value: Box::new(value),
                                line,
                            },
                        ],
                        line,
                    },
                    Node::AssignDynamic {
                        name,
                        op: first_op,
                        value: first_value,
                        line: first_line,
                    } => Node::Group {
                        items: vec![
                            Node::AssignDynamic {
                                name: name.clone(),
                                op: first_op,
                                value: first_value,
                                line: first_line,
                            },
                            Node::AssignDynamic {
                                name,
                                op,
                                value: Box::new(value),
                                line,
                            },
                        ],
                        line,
                    },
                    _ => unreachable!(),
                }
            }
            _ => {
                // Measured on the binary of v2.0.19: the
                // assignment of an expression is refused at the load, and
                // the text of it is named.
                return Err(SyntaxError {
                    message: format!(
                        "Invalid assignment.\n     Specifically: {} {}",
                        operator.value,
                        the_source_of_the_tokens(self, start, end)
                    ),
                    line,
                    column: operator.column,
                });
            }
        })
    }

    /// The `super` of v2: the base of the class where the method was
    /// defined.
    ///
    /// The keyword is only valid inside a class, and it has to be followed
    /// by `.`, `[` or `(`.
    pub(super) fn parse_super(&mut self, token: Token) -> Result<Node, SyntaxError> {
        // The token of the keyword is the one before the place the parser
        // is at now.
        let start = self.position - 1;
        let (shape, text) = the_shape_of_a_super(self, start, false);
        if shape == TheShapeOfASuper::Bare {
            // The keyword has to be followed by `.`, `[` or `(`.
            return Err(self.error("Syntax error.\n     Specifically: super"));
        }
        if !self.in_class {
            return Err(self.error(format!(
                "\"Super\" is valid only inside a class.\n     Specifically: {text}"
            )));
        }
        if shape == TheShapeOfASuper::Call {
            // `super()` is `super.call()`.
            self.expect_op("(")?;
            let arguments = self.parse_arguments()?;
            self.expect_op(")")?;
            return Ok(Node::MethodCall {
                target: Box::new(Node::Super { line: token.line }),
                name: MemberName::Text("Call".to_string()),
                arguments,
                line: token.line,
            });
        }
        Ok(Node::Super { line: token.line })
    }

    /// A statement that asks the base: `super.__Init()`.
    ///
    /// The `super` alone is a command of v2 at the top level, and it is
    /// refused with the name of the call.
    pub(super) fn parse_super_statement(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let (shape, text) = the_shape_of_a_super(self, self.position, true);
        if shape == TheShapeOfASuper::Bare {
            if self.in_class {
                return Err(self.error("Syntax error.\n     Specifically: super"));
            }
            return Err(
                self.error("\"Super\" is valid only inside a class.\n     Specifically: super()")
            );
        }
        if !self.in_class {
            // Measured on the binary of v2.0.19: the statement
            // is a call, and the text of the call carries the parentheses
            // that the statement does not write.
            return Err(self.error(format!(
                "\"Super\" is valid only inside a class.\n     Specifically: {text}"
            )));
        }
        let node = self.the_expression_of_a_statement()?;
        let legacy = self.the_legacy_list()?;
        self.end_of_statement()?;
        let mut statements = vec![node];
        statements.extend(legacy);
        Ok(statements)
    }

    /// A call in an expression: the name, the arguments, the closing paren.
    /// The arguments of a native call, with the names of variables as
    /// references.
    ///
    /// Measured on the binary of v1.1.37.02: the argument of
    /// the `DllCall` of the v1 that is the name of a variable is the
    /// variable, and the native call writes into it when the type asks for
    /// the address of one -- the `DllCall("gdiplus\GdiplusStartup",
    /// "UPtr*", pToken, ...)` of a script of the v1 answers the token in
    /// `pToken`. An expression in that place is a value, and the call
    /// writes nowhere: the `pToken+0` of the same place leaves the token in
    /// the variable of the name only.
    pub(super) fn the_names_of_the_native_call(&self, name: &str, arguments: Vec<Node>) -> Vec<Node> {
        if !self.dialect.the_native_call_takes_the_name_of_the_variable()
            || !name.eq_ignore_ascii_case("DllCall")
        {
            return arguments;
        }
        arguments
            .into_iter()
            .map(|argument| match argument {
                Node::Var { name, line } => Node::VarRef { name, line },
                other => other,
            })
            .collect()
    }

    /// The refusal of the load to the argument of `IsSet` that the dialect
    /// does not take.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the argument
    /// is refused when the script loads, the reason is the one of the dialect,
    /// and the text that is named is the source of the statement from the
    /// `IsSet` of the call to the end of the line.
    ///
    /// The number of the arguments is asked before the argument is: the
    /// `IsSet(1, 2)` of both binaries is refused with the words of the arity,
    /// and a call that carries no argument at all -- or a hole where the
    /// argument is -- is the business of the arity as well.
    ///
    /// The v2.0.33 takes a variable and the forms that name one, and refuses
    /// everything else with "IsSet requires a variable.". The v2.1-alpha.39
    /// takes a variable or an expression that may have no value, and refuses
    /// everything else with "IsSet requires a variable or unset expression.".
    pub(super) fn the_refusal_of_the_argument_of_is_set(
        &self,
        name: &str,
        arguments: &[Node],
        at: usize,
    ) -> Option<SyntaxError> {
        if self.dialect.is_the_v1() || !name.eq_ignore_ascii_case("isset") {
            return None;
        }
        let [argument] = arguments else {
            return None;
        };
        if matches!(argument, Node::Empty { .. }) {
            return None;
        }
        let takes_an_unset_expression = self.dialect.policy().parser.the_chain_may_be_skipped;
        let taken = if takes_an_unset_expression {
            the_argument_of_is_set_may_be_unset(argument)
        } else {
            the_argument_of_is_set_is_a_variable(argument)
        };
        if taken {
            return None;
        }
        let token = self.tokens.get(at)?;
        let reason = if takes_an_unset_expression {
            "IsSet requires a variable or unset expression."
        } else {
            "IsSet requires a variable."
        };
        Some(SyntaxError {
            message: format!(
                "{reason}\n     Specifically: {}",
                the_source_of_the_rest_of_the_statement(self, at)
            ),
            line: token.line,
            column: token.column,
        })
    }

    pub(super) fn parse_call(&mut self, name: String, line: u32) -> Result<Node, SyntaxError> {
        // The name of the call is the token that comes before the parenthesis,
        // and the text that the refusal of the v1 names is the text of the
        // call, from the name to the parenthesis that closes it.
        let at = self.position - 1;
        self.expect_op("(")?;
        // The parenthesis that opens the call: the line of the refusal of the
        // call that is not closed is its line.
        let open_line = self.tokens[self.position - 1].line;
        let (arguments, missing) = self.the_arguments_of_a_call(&name, open_line)?;
        // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the
        // argument of `IsSet` that the dialect does not take is refused at the
        // load, and the text that the refusal names begins at the `IsSet`.
        if let Some(refusal) = self.the_refusal_of_the_argument_of_is_set(&name, &arguments, at) {
            return Err(refusal);
        }
        // Measured on the binary of v1.1.37.02: the argument
        // of the `DllCall` of the v1 that is the name of a variable is the
        // variable, and the native call writes into it when the type asks
        // for the address of one -- the `DllCall("gdiplus\GdiplusStartup",
        // "UPtr*", pToken, ...)` of a script of the v1 answers the
        // token in `pToken`. An expression in that place is a value, and
        // the call writes nowhere.
        let arguments = self.the_names_of_the_native_call(&name, arguments);
        if self.dialect.refuses_the_call_of_a_function_at_the_load() {
            self.the_call_of_the_v1_is_recorded(&name, &arguments, at, missing, false, true);
        }
        self.the_call_of_the_v2_is_recorded(&name, &arguments, line);
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // call that takes the operand that is not there is the operand that is
        // not there: the `StrLen(1 +)` is the empty text, and not the zero
        // that the `StrLen` of the empty text answers.
        if self
            .dialect
            .the_operand_that_is_not_there_poisons_the_value_that_holds_it()
            && arguments.iter().any(the_operand_is_not_there)
        {
            return Ok(Node::Unset { line });
        }
        Ok(Node::Call {
            name,
            arguments,
            line,
        })
    }

    /// The arguments of a call, and the parenthesis that closes them.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not need the parenthesis that closes the call of a name that is
    /// not a function: the `x := abc(c` is refused at the load with "Call to
    /// nonexistent function.\n     Specifically: abc(c", and the parse of it
    /// does not fail. The arguments of it are the rest of the line, and the
    /// list that is not closed does not go on to the line that comes next.
    ///
    /// The call of a name that is a function needs the parenthesis, and the
    /// `x := f(1` is refused with "Missing ")"". The name of a function of
    /// the script may be defined after the call, so the failure of it waits
    /// for the end of the parse. The name of a built-in is known at the
    /// parse, and the failure of it is made there.
    ///
    /// The v2 needs the parenthesis always.
    pub(super) fn the_arguments_of_a_call(
        &mut self,
        name: &str,
        open_line: u32,
    ) -> Result<(Vec<Node>, Option<SyntaxError>), SyntaxError> {
        if self.dialect.the_closing_parenthesis_of_a_call_is_needed() {
            let arguments = self.parse_arguments()?;
            self.expect_op(")").map_err(|error| {
                self.the_error_with_the_line_of_the_open_bracket(error, open_line)
            })?;
            return Ok((arguments, None));
        }
        // The list is empty and the parenthesis is not there.
        if self.at_the_end_of_the_line() {
            let at = self.position;
            return Ok((
                Vec::new(),
                Some(self.the_error_of_a_missing_parenthesis(at)),
            ));
        }
        let arguments = match self.parse_arguments() {
            Ok(arguments) => arguments,
            Err(error) => {
                // The list is not closed, and the arguments of it are the rest
                // of the line.
                if !self.at_the_end_of_the_line() {
                    return Err(error);
                }
                Vec::new()
            }
        };
        let at = self.position;
        match self.expect_op(")") {
            Ok(_) => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 reads the rest of the line as text when
                // the name of the call is not a function: the `MyFunc() { return
                // 2 }` is refused at the load with "Call to nonexistent
                // function.", and the brace of it is not refused. When the
                // name is a function, the rest of the line is read, and the
                // `f(1) { return 2 }` is refused with "Unexpected "{"".
                if self
                    .dialect
                    .the_tail_of_a_call_to_a_name_that_is_not_a_function_is_text()
                    && !self.the_name_is_a_function(name)
                {
                    self.position = the_end_of_the_line_of(self, self.position);
                }
                Ok((arguments, None))
            }
            Err(error) => {
                if self.the_name_is_a_builtin_function(name) {
                    return Err(error);
                }
                // The token that is where the parenthesis should be is not
                // consumed, and the arguments of the call of the v1 end at
                // the end of the line: the list does not go on to the line
                // that comes next.
                let mut at = at;
                while at > 0 && self.tokens[at - 1].kind == TokenKind::Newline {
                    at -= 1;
                }
                self.position = at;
                Ok((arguments, Some(error)))
            }
        }
    }

    /// Whether the line of the token that is there ends there.
    pub(super) fn at_the_end_of_the_line(&self) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Newline || token.kind == TokenKind::Eof
    }

    /// The failure of the parenthesis that closes a list of arguments and
    /// that is not there.
    pub(super) fn the_error_of_a_missing_parenthesis(&self, at: usize) -> SyntaxError {
        let line = self.tokens.get(at).map(|token| token.line).unwrap_or(0);
        let column = self.tokens.get(at).map(|token| token.column).unwrap_or(0);
        SyntaxError {
            message: "Missing \")\"".to_string(),
            line,
            column,
        }
    }

    /// Whether the name is a built-in of the dialect that is a function.
    pub(super) fn the_name_is_a_builtin_function(&self, name: &str) -> bool {
        let wanted = name.to_lowercase();
        self.the_builtins_of_the_name(&wanted).iter().any(|builtin| {
            builtin.kind == crate::builtins::BuiltinKind::Function
        }) || self
            .dialect
            .the_builtin_of_the_extension(&wanted)
            .is_some_and(|builtin| builtin.kind == crate::builtins::BuiltinKind::Function)
    }

    /// The `new` of the v1: `new C` and `new C(5)`.
    ///
    /// Measured on the binary of v1.1.37.02: the name that
    /// follows the word is the class, and the parenthesis that may follow
    /// the name of the class carries the arguments of the constructor.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the class may be followed by the name of the class that it
    /// holds: the `new C.D` is an instance of D, and the `new o.D` is an
    /// instance of the class that the instance of C holds, and the
    /// `new this.D` is an instance of the class that the instance of the
    /// method holds.
    pub(super) fn parse_new(&mut self, line: u32) -> Result<Node, SyntaxError> {
        let token = self.next();
        let mut path = vec![token.value.to_lowercase()];
        while self.at_op(&["."]) {
            self.next();
            let name = self.next();
            path.push(name.value.to_lowercase());
        }
        let mut arguments = Vec::new();
        if self.at_op(&["("]) && !self.peek().spaced {
            self.expect_op("(")?;
            arguments = self.parse_arguments()?;
            self.expect_op(")")?;
        }
        Ok(Node::New {
            path,
            arguments,
            line,
        })
    }

    /// The method of the v1 is recorded, and it is checked at the end of the
    /// parse.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// number of the arguments of a method is not checked at the load -- the
    /// `o.Say(1, 2)` is accepted -- and the list of the arguments that ends
    /// with a blank is refused at the load all the same: the `o.Say(1,)` is
    /// refused with "Blank parameter", and the name of it is the text of the
    /// call, from the dot.
    pub(super) fn the_method_of_the_v1_is_recorded(&mut self, arguments: &[Node], at: usize) {
        if !self.dialect.refuses_the_call_of_a_function_at_the_load() {
            return;
        }
        // The list of the arguments that does not end with a blank is
        // accepted: the number of the arguments of a method is not checked
        // at the load.
        let blanks = the_groups_of_the_blanks(arguments);
        let ends_with_a_blank = blanks
            .last()
            .is_some_and(|(start, size)| start + size == arguments.len());
        if !ends_with_a_blank {
            return;
        }
        self.the_call_of_the_v1_is_recorded("", arguments, at, None, false, false);
    }

    /// The call of the v1 is recorded, and it is checked at the end of the
    /// parse.
    ///
    /// Measured on the binary of v1.1.37.02: the call is
    /// refused at the load, and the text of it is the text of the script.
    /// Measured on the binary of AutoHotkey v1.1.37.02: the text
    /// that the refusal names is the rest of the line, from the name of the
    /// call: the `x := abc(c) + 1` is refused with "Call to nonexistent
    /// function.\n     Specifically: abc(c) + 1", and the same is true of the
    /// complaint of the number of the arguments that is wrong.
    pub(super) fn the_call_of_the_v1_is_recorded(
        &mut self,
        name: &str,
        arguments: &[Node],
        at: usize,
        missing: Option<SyntaxError>,
        the_call_is_the_statement: bool,
        the_arity_is_checked: bool,
    ) {
        let line = self.tokens.get(at).map(|token| token.line).unwrap_or(0);
        let column = self.tokens.get(at).map(|token| token.column).unwrap_or(0);
        self.calls.push(TheCallOfTheScript {
            name: name.to_lowercase(),
            written: name.to_string(),
            count: arguments.len(),
            blanks: the_groups_of_the_blanks(arguments),
            the_arity_is_checked,
            source: String::new(),
            v1_location: Some((at, the_call_is_the_statement)),
            line,
            column,
            missing,
            scope: self.scope_of_the_functions.clone(),
            module: self.current_module.clone(),
        });
    }

    /// A call of the v2 is recorded for the check of the arity at the load.
    ///
    /// Measured on the binary of v2.0.19: the v2 checks the number of the
    /// arguments of a call to a function that it resolves -- a built-in or a
    /// function of the script -- when the script loads. A call with an
    /// argument that is not there, or that spreads an array, is left to the
    /// run: the load counts the plain arguments.
    pub(super) fn the_call_of_the_v2_is_recorded(&mut self, name: &str, arguments: &[Node], line: u32) {
        if !self.dialect.policy().parser.the_arity_of_the_call_is_checked_at_the_load {
            return;
        }
        // Measured on the binary of v2.0.33: omitted arguments (`f(, 2)`,
        // `ShowTimedToolTip("a", 2, , , , "g")`) still count toward arity and
        // fail at load time if a required parameter is omitted or `count > max`.
        // Only variadic spread (`arr*`) defers the argument count to runtime.
        let has_spread = arguments
            .iter()
            .any(|argument| matches!(argument, Node::Spread { .. }));
        self.calls.push(TheCallOfTheScript {
            name: name.to_lowercase(),
            written: name.to_string(),
            count: arguments.len(),
            blanks: the_groups_of_the_blanks(arguments),
            the_arity_is_checked: !has_spread,
            source: name.to_string(),
            v1_location: None,
            line,
            column: 0,
            missing: None,
            scope: self.scope_of_the_functions.clone(),
            module: self.current_module.clone(),
        });
    }

    /// The state of the parser, as it is between the statements.
    pub(super) fn the_state_between_the_statements(&self) -> TheStateBetweenTheStatements {
        TheStateBetweenTheStatements {
            blocks: self.blocks,
            derefs: self.derefs,
            loops: self.loops,
            statement_start: self.statement_start,
            in_the_action_of_a_hotkey: self.in_the_action_of_a_hotkey,
            in_the_body_of_a_hotkey: self.in_the_body_of_a_hotkey,
            in_the_condition_of_an_if: self.in_the_condition_of_an_if,
            in_class: self.in_class,
            in_function: self.in_function,
            the_comma_ends_the_value: self.the_comma_ends_the_value,
            in_the_legacy_list: self.in_the_legacy_list,
            in_the_items_of_the_list_of_the_v1: self.in_the_items_of_the_list_of_the_v1,
            the_value_came_from_a_group: self.the_value_came_from_a_group,
            the_star_spreads_the_argument: self.the_star_spreads_the_argument,
            the_refusal_of_the_mark_of_an_operand: self
                .the_refusal_of_the_mark_of_an_operand
                .clone(),
            pending_literal: self.pending_literal,
            expected_bracket: self.expected_bracket,
            parameters: self.parameters.len(),
            scope_of_the_functions: self.scope_of_the_functions.len(),
            assignments: self.assignments.len(),
            nested_functions: self.nested_functions.len(),
            catch_classes: self.catch_classes.len(),
            expressions: self.expressions.len(),
            label_loops: self.label_loops.len(),
            calls: self.calls.len(),
            labels: self.labels.len(),
            hotkeys: self.hotkeys.len(),
            hotkeys_of_the_v2: self.hotkeys_of_the_v2.len(),
            untils_without_a_loop: self.untils_without_a_loop.len(),
            bases: self.bases.len(),
            structs: self.structs.len(),
            missing_calls: self.missing_calls.len(),
            arities_of_the_nested: self.arities_of_the_nested.len(),
        }
    }

    /// The state of the parser is the one that it had before the statement
    /// that failed.
    ///
    /// Measured on the binary of the v2.0.33: the refusal of an expression
    /// does not stop the load of the script, and the parser goes on with the
    /// state that it had -- the depth of the blocks, the scope of the
    /// functions and the hotkeys are the things that the refusal of the
    /// load is decided by.
    pub(super) fn the_state_between_the_statements_is_restored(&mut self, state: &TheStateBetweenTheStatements) {
        self.blocks = state.blocks;
        self.derefs = state.derefs;
        self.loops = state.loops;
        self.statement_start = state.statement_start;
        self.in_the_action_of_a_hotkey = state.in_the_action_of_a_hotkey;
        self.in_the_body_of_a_hotkey = state.in_the_body_of_a_hotkey;
        self.in_the_condition_of_an_if = state.in_the_condition_of_an_if;
        self.in_class = state.in_class;
        self.in_function = state.in_function;
        self.the_comma_ends_the_value = state.the_comma_ends_the_value;
        self.in_the_legacy_list = state.in_the_legacy_list;
        self.in_the_items_of_the_list_of_the_v1 = state.in_the_items_of_the_list_of_the_v1;
        self.the_value_came_from_a_group = state.the_value_came_from_a_group;
        self.the_star_spreads_the_argument = state.the_star_spreads_the_argument;
        self.the_refusal_of_the_mark_of_an_operand =
            state.the_refusal_of_the_mark_of_an_operand.clone();
        self.pending_literal = state.pending_literal;
        self.expected_bracket = state.expected_bracket;
        self.parameters.truncate(state.parameters);
        self.scope_of_the_functions.truncate(state.scope_of_the_functions);
        self.assignments.truncate(state.assignments);
        self.nested_functions.truncate(state.nested_functions);
        self.catch_classes.truncate(state.catch_classes);
        self.expressions.truncate(state.expressions);
        self.label_loops.truncate(state.label_loops);
        self.calls.truncate(state.calls);
        self.labels.truncate(state.labels);
        self.hotkeys.truncate(state.hotkeys);
        self.hotkeys_of_the_v2.truncate(state.hotkeys_of_the_v2);
        self.untils_without_a_loop.truncate(state.untils_without_a_loop);
        self.bases.truncate(state.bases);
        self.structs.truncate(state.structs);
        self.missing_calls.truncate(state.missing_calls);
        self.arities_of_the_nested.truncate(state.arities_of_the_nested);
    }

    /// The end of the statement that begins at `from`.
    ///
    /// The braces of the statement are counted, and the statement ends at
    /// the newline that comes after them. The `else` and the `catch` and the
    /// `finally` that come after the body of a construct are a part of the
    /// statement, and the statement goes on with them.
    ///
    /// Measured on the binary of the v2.0.33: the body of a construct may
    /// be on the line that comes, and the `finally` of a `try` whose body is
    /// closed is a part of the statement of the `try`.
    pub(super) fn the_end_of_the_statement(&self, from: usize) -> usize {
        let mut depth = 0i32;
        let mut at = from;
        loop {
            while at < self.tokens.len() {
                let token = &self.tokens[at];
                if token.kind == TokenKind::Eof {
                    return at;
                }
                if token.kind == TokenKind::Newline && depth <= 0 {
                    break;
                }
                if token.kind == TokenKind::Op {
                    match token.value.as_str() {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        _ => {}
                    }
                }
                at += 1;
            }
            // The line that comes may continue the statement: the `else`
            // and the `catch` and the `finally` that follow the body of a
            // construct are a part of it.
            let mut next = at;
            while next < self.tokens.len() && self.tokens[next].kind == TokenKind::Newline {
                next += 1;
            }
            let continues = self
                .tokens
                .get(next)
                .map(|token| {
                    token.kind == TokenKind::Keyword
                        && matches!(
                            token.value.to_lowercase().as_str(),
                            "else" | "catch" | "finally"
                        )
                })
                .unwrap_or(false);
            if !continues {
                return at;
            }
            at = next;
        }
    }
}

/// Whether the scope of a function may be seen from the scope of a call.
///
/// Measured on the binary of the v2.0.33: the scope of a function that is
/// written inside another one is the chain of the names of the functions
/// that hold it, and a call sees it only when the chain of the call begins
/// with it.
pub(super) fn the_scope_may_see(scope: &[String], scope_of_the_call: &[String]) -> bool {
    scope.len() <= scope_of_the_call.len()
        && scope
            .iter()
            .zip(scope_of_the_call.iter())
            .all(|(one, other)| one == other)
}

/// The arity of a function of the script: the least number of the arguments
/// and the most.
///
/// Measured on the binary of v1.1.37.02: the parameter that
/// has a default may be left out, and the parameter that takes the rest of
/// the arguments takes none of them.
pub(super) fn the_arity_of_the_parameters(parameters: &[Parameter]) -> (usize, usize) {
    let required = parameters.iter().filter(|parameter| parameter.is_required()).count();
    let most = if parameters.iter().any(|parameter| parameter.variadic) {
        usize::MAX
    } else {
        parameters.len()
    };
    (required, most)
}

/// The groups of the arguments of a call that are not there: the place of the
/// first one of the group and the number of them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// counts the arguments that are not there, and the place where they are
/// decides the complaint of the call: the `f(, 1)` is refused with "Blank
/// parameter" and the `f(1,)` is refused with "Too many parameters passed to
/// function." when f takes one parameter.
pub(super) fn the_groups_of_the_blanks(arguments: &[Node]) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut index = 0;
    while index < arguments.len() {
        if !matches!(arguments[index], Node::Empty { .. }) {
            index += 1;
            continue;
        }
        let start = index;
        while index < arguments.len() && matches!(arguments[index], Node::Empty { .. }) {
            index += 1;
        }
        groups.push((start, index - start));
    }
    groups
}

/// The complaint of the v1 about the list of the arguments of a call.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the argument that is not there with "Blank parameter", and the
/// place where it is decides when the complaint is that one and when it is
/// the number of the arguments. The `f(,)` and the `f(, 1)` are refused with
/// "Blank parameter", and the `f(1,)` is refused with "Too many parameters
/// passed to function." when f takes one parameter. The name that is not a
/// function is refused before this one: the `zzz(,)` is refused with "Call to
/// nonexistent function.".
pub(super) fn the_complaint_of_the_arguments(
    call: &TheCallOfTheScript,
    least: usize,
    most: usize,
) -> Option<&'static str> {
    // The parameters that are done.
    let mut done = 0;
    // The argument that is read.
    let mut index = 0;
    for (start, size) in &call.blanks {
        // The parameters that came before the group and that are there.
        while index < *start {
            if done >= most {
                return Some("Too many parameters passed to function.");
            }
            done += 1;
            index += 1;
        }
        // The group of the arguments that are not there.
        if done >= most {
            return Some("Too many parameters passed to function.");
        }
        // The argument that is not there and that is the last one of the list.
        if start + size == call.count {
            return Some("Blank parameter");
        }
        // The argument that is not there and that comes before the least
        // number of the parameters.
        if done < least {
            return Some("Blank parameter");
        }
        done += size;
        index = start + size;
    }
    // The parameters that came after the last group.
    while index < call.count {
        if done >= most {
            return Some("Too many parameters passed to function.");
        }
        done += 1;
        index += 1;
    }
    if done < least {
        return Some("Too few parameters passed to function.");
    }
    None
}

/// Whether the value is a text that was written as a literal.
///
/// Measured on the binary of v2.0.19: the operator that/// wants a number may not follow a literal text, and a variable that holds
/// one is not a literal. The concatenation of two literal texts is a
/// literal text, and the concatenation of a text and a number is not.
pub(super) fn the_literal_is_a_text(node: &Node) -> bool {
    match node {
        Node::Literal {
            value: LiteralValue::Text(_),
            ..
        } => true,
        Node::Binary {
            op: BinaryOp::Concat,
            left,
            right,
            ..
        } => the_literal_is_a_text(left) && the_literal_is_a_text(right),
        _ => false,
    }
}

/// Whether the operand of the v1 ends in a literal text: the text itself,
/// or the join whose right side ends in one. The `a . "b" -1` of the v1
/// joins the "5b" and the -1.
pub(super) fn the_v1_operand_ends_in_a_literal(node: &Node) -> bool {
    match node {
        Node::Literal {
            value: LiteralValue::Text(_),
            ..
        } => true,
        Node::Binary { right, .. } => the_v1_operand_ends_in_a_literal(right),
        _ => false,
    }
}

/// Whether the expression holds the operand that is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// operand that is not there poisons the operation that holds it: the
/// `not (1 +)` is the empty text, and not the one that the `not` of the empty
/// text answers. The `&&` and the `||` are the exception, and the parser
/// keeps them: when the left side decides, the answer is one or zero.
pub(super) fn the_operand_is_not_there(node: &Node) -> bool {
    match node {
        Node::Unset { .. } => true,
        Node::Group { items, .. } => items.iter().any(the_operand_is_not_there),
        Node::Unary { operand, .. } => the_operand_is_not_there(operand),
        Node::Binary { left, right, .. } => {
            the_operand_is_not_there(left) || the_operand_is_not_there(right)
        }
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            the_operand_is_not_there(condition)
                || the_operand_is_not_there(then)
                || the_operand_is_not_there(otherwise)
        }
        // The member of the value that holds the operand that is not there is
        // the operand that is not there: the `f(1 +).y` and the `f(1 +)[1]`.
        Node::Property { target, .. } => the_operand_is_not_there(target),
        Node::Index { target, index, .. } => {
            the_operand_is_not_there(target) || the_operand_is_not_there(index)
        }
        Node::MethodCall { target, .. } => the_operand_is_not_there(target),
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            the_operand_is_not_there(target)
                || the_operand_is_not_there(key)
                || arguments.iter().any(the_operand_is_not_there)
        }
        Node::ConcatCall {
            target, arguments, ..
        } => the_operand_is_not_there(target) || arguments.iter().any(the_operand_is_not_there),
        _ => false,
    }
}

/// The operation of the v1 that holds the operand that is not there on its
/// right side, when the collapse of the line can carry it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the operand that is not
/// there of an expression takes the place of the **left** side of the
/// operation of the lowest precedence -- the last one of them when there are
/// more than one -- and everything that was read before it becomes the right
/// side of it: the `2 - 3 -` is `x - (2 - 3)` and the `2 * 3 +` is
/// `x + (2 * 3)`. When the right side already holds the operand that is not
/// there on its left, the operation of this level takes the place of the
/// left side of that one: the `2 - 3 *` is `x - (2 * 3)` and the
/// `3 . 4 +` is `x . (3 + 4)`.
pub(super) fn the_operation_that_carries_the_operand_that_is_not_there(
    left: &Node,
    op: BinaryOp,
    right: &Node,
    line: u32,
) -> Option<Node> {
    if the_operand_is_not_there(left) {
        return None;
    }
    let hole = || Node::Unset { line };
    match right {
        // The operand that is not there is the right side of this operation.
        Node::Unset { .. } => Some(Node::Binary {
            op,
            left: Box::new(hole()),
            right: Box::new(left.clone()),
            line,
        }),
        // The operand that is not there is the left side of the operation
        // that this one holds on its right: the operation of this level
        // takes that place.
        Node::Binary {
            op: inner,
            left: inner_left,
            right: inner_right,
            ..
        } if matches!(inner_left.as_ref(), Node::Unset { .. })
            && !the_operand_is_not_there(inner_right) =>
        {
            Some(Node::Binary {
                op,
                left: Box::new(hole()),
                right: Box::new(Node::Binary {
                    op: *inner,
                    left: Box::new(left.clone()),
                    right: inner_right.clone(),
                    line,
                }),
                line,
            })
        }
        _ => None,
    }
}

/// Whether the list of the v1 holds nothing: the `()` and the `(())` that
/// wraps one.
pub(super) fn the_list_of_the_v1_holds_nothing(node: &Node) -> bool {
    match node {
        Node::Group { items, .. } => {
            items.is_empty() || (items.len() == 1 && the_list_of_the_v1_holds_nothing(&items[0]))
        }
        _ => false,
    }
}

/// Whether the item of a list of the v1 is not there.
pub(super) fn the_item_of_the_v1_is_not_there(node: &Node) -> bool {
    match node {
        Node::Empty { .. } => true,
        Node::Group { .. } => the_list_of_the_v1_holds_nothing(node),
        _ => false,
    }
}

/// Whether the node is an operand of the v1 that is not there: the operand
/// that is not there of the parser, an item of a list that is not there, or a
/// list that holds nothing.
pub(super) fn the_hole_of_the_v1(node: &Node) -> bool {
    matches!(node, Node::Unset { .. } | Node::Empty { .. }) || the_list_of_the_v1_holds_nothing(node)
}

/// The value that the statement of the v1 writes, when it writes one.
pub(super) fn the_value_of_the_statement_of_the_v1(statement: &Node) -> Option<&Node> {
    match statement {
        Node::Assign { value, .. }
        | Node::AssignIndex { value, .. }
        | Node::AssignProperty { value, .. }
        | Node::AssignCall { value, .. }
        | Node::AssignDynamic { value, .. }
        | Node::Expression { value, .. }
        | Node::LegacyExpression { value, .. } => Some(value),
        _ => None,
    }
}

/// The name of the variable that the statement of the v1 writes, when it
/// writes the name of a variable and nothing else.
pub(super) fn the_name_of_the_target_of_the_statement_of_the_v1(statement: &Node) -> Option<&str> {
    match statement {
        Node::Assign {
            name,
            op: AssignOp::Set,
            ..
        } => Some(name),
        _ => None,
    }
}

/// Whether the statement of the v1 holds an operand that is not there.
pub(super) fn the_statement_of_the_v1_holds_a_hole(statement: &Node) -> bool {
    match the_value_of_the_statement_of_the_v1(statement) {
        Some(value) => the_count_of_the_holes_of_the_v1(value) > 0,
        None => false,
    }
}

/// Whether the statement of the v1 holds the operand that is not there of the
/// parser that the collapse of the line does not carry: the `not` of an
/// operand that is not there, and the operand that is not there of an
/// operation that is not the left side of one.
pub(super) fn the_statement_of_the_v1_holds_the_operand_that_is_not_there(statement: &Node) -> bool {
    match the_value_of_the_statement_of_the_v1(statement) {
        Some(value) => the_operand_that_the_collapse_does_not_carry(value),
        None => false,
    }
}

/// Whether the expression holds an operand that is not there that the
/// collapse of the line does not carry.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the operand that is not
/// there on the left side of an operation is carried -- the collapse reads
/// the target of the statement that holds it in its place. The `&&` and the
/// `||` are not carried: the side that is on the left decides at the run
/// whether the line collapses at all, and the line runs as it was written
/// when it does.
pub(super) fn the_operand_that_the_collapse_does_not_carry(node: &Node) -> bool {
    match node {
        Node::Unset { .. } => true,
        Node::Binary {
            op, left, right, ..
        } => {
            if matches!(op, BinaryOp::And | BinaryOp::Or) {
                return the_operand_is_not_there(left) || the_operand_is_not_there(right);
            }
            let carried = matches!(left.as_ref(), Node::Unset { .. });
            (!carried && the_operand_that_the_collapse_does_not_carry(left))
                || the_operand_that_the_collapse_does_not_carry(right)
        }
        Node::Group { items, .. } => {
            items.iter().any(the_operand_that_the_collapse_does_not_carry)
        }
        Node::Unary { operand, .. } => the_operand_that_the_collapse_does_not_carry(operand),
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            the_operand_that_the_collapse_does_not_carry(condition)
                || the_operand_that_the_collapse_does_not_carry(then)
                || the_operand_that_the_collapse_does_not_carry(otherwise)
        }
        Node::Property { target, .. } => the_operand_that_the_collapse_does_not_carry(target),
        Node::Index { target, index, .. } => {
            the_operand_that_the_collapse_does_not_carry(target)
                || the_operand_that_the_collapse_does_not_carry(index)
        }
        Node::MethodCall { target, .. } => the_operand_that_the_collapse_does_not_carry(target),
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            the_operand_that_the_collapse_does_not_carry(target)
                || the_operand_that_the_collapse_does_not_carry(key)
                || arguments
                    .iter()
                    .any(the_operand_that_the_collapse_does_not_carry)
        }
        Node::ConcatCall {
            target, arguments, ..
        } => {
            the_operand_that_the_collapse_does_not_carry(target)
                || arguments
                    .iter()
                    .any(the_operand_that_the_collapse_does_not_carry)
        }
        _ => false,
    }
}

/// The number of the operands of the v1 that are not there in the expression.
pub(super) fn the_count_of_the_holes_of_the_v1(node: &Node) -> usize {
    match node {
        Node::Unset { .. } | Node::Empty { .. } => 1,
        Node::Group { items, .. } => {
            if the_list_of_the_v1_holds_nothing(node) {
                return 1;
            }
            items
                .iter()
                .map(|item| {
                    if the_item_of_the_v1_is_not_there(item) {
                        1
                    } else {
                        the_count_of_the_holes_of_the_v1(item)
                    }
                })
                .sum()
        }
        Node::ArrayLiteral { items, .. } => items
            .iter()
            .map(|item| match item {
                None => 1,
                Some(item) => the_count_of_the_holes_of_the_v1(item),
            })
            .sum(),
        Node::Unary { operand, .. } => the_count_of_the_holes_of_the_v1(operand),
        Node::Binary { left, right, .. } => {
            the_count_of_the_holes_of_the_v1(left) + the_count_of_the_holes_of_the_v1(right)
        }
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            the_count_of_the_holes_of_the_v1(condition)
                + the_count_of_the_holes_of_the_v1(then)
                + the_count_of_the_holes_of_the_v1(otherwise)
        }
        Node::Index { target, index, .. } => {
            the_count_of_the_holes_of_the_v1(target) + the_count_of_the_holes_of_the_v1(index)
        }
        Node::Property { target, .. } => the_count_of_the_holes_of_the_v1(target),
        Node::Call { arguments, .. } => arguments
            .iter()
            .map(|argument| {
                if the_hole_of_the_v1(argument) {
                    1
                } else {
                    the_count_of_the_holes_of_the_v1(argument)
                }
            })
            .sum(),
        Node::MethodCall {
            target, arguments, ..
        } => {
            the_count_of_the_holes_of_the_v1(target)
                + arguments
                    .iter()
                    .map(the_count_of_the_holes_of_the_v1)
                    .sum::<usize>()
        }
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            the_count_of_the_holes_of_the_v1(target)
                + the_count_of_the_holes_of_the_v1(key)
                + arguments
                    .iter()
                    .map(the_count_of_the_holes_of_the_v1)
                    .sum::<usize>()
        }
        Node::ConcatCall {
            target, arguments, ..
        } => {
            the_count_of_the_holes_of_the_v1(target)
                + arguments
                    .iter()
                    .map(the_count_of_the_holes_of_the_v1)
                    .sum::<usize>()
        }
        _ => 0,
    }
}

/// The expression of the line that collapses, with every operand that is not
/// there reading the variable of the target of the statement that holds it.
///
/// Measured on the binary of v1.1.37.02: an operand that is not there reads
/// the variable where it is -- the `() + 1` is `x + 1` and the `!()` is `!x`.
/// The list that holds an item that is not there runs every item of it, and
/// the value of the list is the operand that is not there: the
/// `(1, F(),, G())` runs `F()` and `G()` and answers `x`. The argument of a
/// call that is not there is the **first** argument of the call, and the
/// other arguments follow it: the `H(1, (), 2)` calls `H(x, 1, 2)`. The
/// argument of a call that goes through a value is not read at all: the
/// `f.Method(())` and the `g.Call(())` make no call, and the answer is blank.
pub(super) fn the_expression_with_the_hole_of_the_v1(node: &Node, target: &str, line: u32) -> Node {
    let variable = || Node::Var {
        name: target.to_string(),
        line,
    };
    match node {
        Node::Unset { .. } | Node::Empty { .. } => variable(),
        Node::Group { items, .. } => {
            if the_list_of_the_v1_holds_nothing(node) {
                return variable();
            }
            // The value of a list of the v1 is the **first** of its items --
            // the `y := (1, 2, x)` writes the `1` -- so the operand that is
            // not there is the first item of the list, and the items that
            // were written follow it.
            let mut kept: Vec<Node> = Vec::with_capacity(items.len() + 1);
            if items.iter().any(the_item_of_the_v1_is_not_there) {
                kept.push(variable());
            }
            kept.extend(
                items
                    .iter()
                    .filter(|item| !the_item_of_the_v1_is_not_there(item))
                    .map(|item| the_expression_with_the_hole_of_the_v1(item, target, line)),
            );
            Node::Group {
                items: kept,
                line: node.line(),
            }
        }
        Node::Unary { op, operand, .. } => Node::Unary {
            op: *op,
            operand: Box::new(the_expression_with_the_hole_of_the_v1(operand, target, line)),
            line: node.line(),
        },
        Node::Binary { op, left, right, .. } => Node::Binary {
            op: *op,
            left: Box::new(the_expression_with_the_hole_of_the_v1(left, target, line)),
            right: Box::new(the_expression_with_the_hole_of_the_v1(right, target, line)),
            line: node.line(),
        },
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => Node::Ternary {
            condition: Box::new(the_expression_with_the_hole_of_the_v1(condition, target, line)),
            then: Box::new(the_expression_with_the_hole_of_the_v1(then, target, line)),
            otherwise: Box::new(the_expression_with_the_hole_of_the_v1(otherwise, target, line)),
            line: node.line(),
        },
        Node::Index {
            target: it,
            index,
            also,
            ..
        } => Node::Index {
            target: Box::new(the_expression_with_the_hole_of_the_v1(it, target, line)),
            index: Box::new(the_expression_with_the_hole_of_the_v1(index, target, line)),
            also: also.clone(),
            line: node.line(),
        },
        Node::Property {
            target: it, name, ..
        } => Node::Property {
            target: Box::new(the_expression_with_the_hole_of_the_v1(it, target, line)),
            name: name.clone(),
            line: node.line(),
        },
        Node::Call { name, arguments, .. } => {
            let mut kept: Vec<Node> = Vec::with_capacity(arguments.len());
            if arguments.iter().any(the_hole_of_the_v1) {
                kept.push(variable());
            }
            kept.extend(
                arguments
                    .iter()
                    .filter(|argument| !the_hole_of_the_v1(argument))
                    .map(|argument| the_expression_with_the_hole_of_the_v1(argument, target, line)),
            );
            Node::Call {
                name: name.clone(),
                arguments: kept,
                line: node.line(),
            }
        }
        // The arguments of a call that goes through a value are not read:
        // the call is not made, and the answer is blank.
        Node::MethodCall {
            target: it,
            name,
            arguments,
            ..
        } => Node::MethodCall {
            target: Box::new(the_expression_with_the_hole_of_the_v1(it, target, line)),
            name: name.clone(),
            arguments: arguments.clone(),
            line: node.line(),
        },
        Node::MethodCallByKey {
            target: it,
            key,
            arguments,
            ..
        } => Node::MethodCallByKey {
            target: Box::new(the_expression_with_the_hole_of_the_v1(it, target, line)),
            key: key.clone(),
            arguments: arguments.clone(),
            line: node.line(),
        },
        Node::ConcatCall {
            target: it,
            arguments,
            ..
        } => Node::ConcatCall {
            target: Box::new(the_expression_with_the_hole_of_the_v1(it, target, line)),
            arguments: arguments
                .iter()
                .map(|argument| the_expression_with_the_hole_of_the_v1(argument, target, line))
                .collect(),
            line: node.line(),
        },
        other => other.clone(),
    }
}

/// Whether the operator wants a number.
///
/// Measured on the binary of v2.0.19: the addition, the
/// subtraction, the multiplication, the power and the bitwise and. The
/// comparison and the concatenation take anything.
pub(super) fn the_operator_wants_a_number(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Add
            | BinaryOp::Subtract
            | BinaryOp::Multiply
            | BinaryOp::Power
            | BinaryOp::BitwiseAnd
    )
}

///
/// Whether the token is a whole number, and it may be the name of a
/// property.
///
/// The numbers of v2 that carry a point are not names: the point of them
/// is the point of a member.
pub(super) fn the_number_is_a_whole_one(token: &Token, dialect: &'static dyn crate::dialect::Dialect) -> bool {
    token.kind == TokenKind::Number
        && matches!(
            the_number_of(&token.value, dialect),
            LiteralValue::Integer(_)
        )
}

/// The literal of a number, as the dialect writes it.
///
/// The v2 reads the number as a number: the hex is a whole number of the
/// base of sixteen, and a number with a point or with an exponent is a
/// float.
///
/// Measured on the binary of v1.1.37.02: the number of the
/// v1 is a "pure number": it keeps the text that was written, and the
/// literal of it is that text.
pub(super) fn the_literal_of_a_number(
    text: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> LiteralValue {
    if dialect.the_number_keeps_the_text_that_was_written() {
        return LiteralValue::Number(text.to_string());
    }
    the_number_of(text, dialect)
}

/// The text of the number of the v1 that a sign negates.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// whole number gives the text of the number that the sign negates -- the
/// `-00123` is "-123", and the `-0x10` is "-16" -- and the float keeps the
/// text that was written, with the sign in front of it: the `-1.50` is
/// "-1.50".
pub(super) fn the_text_of_the_negated_number(text: &str) -> String {
    if crate::v1::the_text_is_a_hex(text) {
        // The hex is a whole number, and the one that does not fit is the
        // largest that fits.
        let number = crate::v1::the_whole_number_of_a_hex(text);
        return number.wrapping_neg().to_string();
    }
    if crate::v1::the_text_is_a_float(text) {
        return format!("-{text}");
    }
    // The whole number of base ten: the sign is part of the value, and the
    // value that does not fit is the one that fits.
    let signed = format!("-{text}");
    match signed.parse::<i64>() {
        Ok(number) => number.to_string(),
        Err(_) => i64::MIN.to_string(),
    }
}

/// The number of a token, as v2 reads it.
///
/// The hex of v2 is a number of the base of sixteen, and it wraps the
/// way the machine does: `0xFFFFFFFFFFFFFFFF` is `-1`. A number with a
/// point or with an exponent is a float, and a number without them is a
/// whole number.
///
/// Measured on the binary of v2.0.19.
///
/// Measured on the binary of v1.1.37.02: the v1 keeps the
/// whole numbers in sixty-four bits, and the one that is written and does
/// not fit is the largest of them.
pub(super) fn the_number_of(text: &str, dialect: &'static dyn crate::dialect::Dialect) -> LiteralValue {
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return match u64::from_str_radix(digits, 16) {
            Ok(number) => LiteralValue::Integer(number as i64),
            Err(_) if !dialect.a_whole_number_that_does_not_fit_is_the_largest_one() => {
                let mut acc = 0u64;
                for b in digits.as_bytes() {
                    if let Some(d) = (*b as char).to_digit(16) {
                        acc = acc.wrapping_mul(16).wrapping_add(d as u64);
                    }
                }
                LiteralValue::Integer(acc as i64)
            }
            Err(_) => LiteralValue::Integer(0),
        };
    }
    if text.contains('.') || text.contains('e') || text.contains('E') {
        return LiteralValue::Float(text.parse::<f64>().unwrap_or(0.0));
    }
    match text.parse::<i64>() {
        Ok(number) => LiteralValue::Integer(number),
        // A whole number that does not fit in the machine is a float.
        Err(_) if !dialect.a_whole_number_that_does_not_fit_is_the_largest_one() => {
            LiteralValue::Float(text.parse::<f64>().unwrap_or(0.0))
        }
        Err(_) => LiteralValue::Integer(i64::MAX),
    }
}

/// Whether the node is the keyword `unset`.
///
/// Measured on the binary of v2.1-alpha.39: the keyword is a name of the
/// language, and its spelling is not the matter -- `Unset` and `UNSET` are
/// the same word, and a group around it is the word.
pub(super) fn the_node_is_the_unset_keyword(node: &Node) -> bool {
    matches!(node, Node::Var { name, .. } if name.eq_ignore_ascii_case("unset"))
}

/// Whether the argument of `IsSet` is a variable, the way the v2.0.33 asks it.
///
/// Measured on the binary of v2.0.33: the name of a variable is taken, and so
/// are the name that the script builds with percent signs, the parenthesis
/// around a name and the `?` that follows it. The word `unset` is not the name
/// of a variable, whatever its spelling is. Nothing else is taken: the member,
/// the item, the call, the assignment, the operator, the value that is written
/// and the reference of a variable are all refused. A spread and a function are
/// not refused by the load -- the refusal of a spread is the one of the run,
/// and a function is a value.
pub(super) fn the_argument_of_is_set_is_a_variable(node: &Node) -> bool {
    match node {
        Node::Var { .. } => !the_node_is_the_unset_keyword(node),
        Node::DynamicName { .. } | Node::Lambda { .. } | Node::Spread { .. } => true,
        // Measured on the binary of v2.0.33: the ternary is the operand of its
        // other arm -- the `IsSet(y ? 1 : z)` and the `IsSet(y ? 1 : z?)` are
        // taken, and the `IsSet(y ? 1 : 2)` is not.
        Node::Ternary { otherwise, .. } => {
            the_argument_of_is_set_is_a_variable(otherwise)
        }
        Node::Maybe { value, .. } | Node::Expression { value, .. } => {
            the_argument_of_is_set_is_a_variable(value)
        }
        Node::Group { items, .. } => {
            items.last().is_some_and(the_argument_of_is_set_is_a_variable)
        }
        _ => false,
    }
}

/// Whether the argument of `IsSet` is a variable or an expression that may
/// have no value, the way the v2.1-alpha.39 asks it.
///
/// Measured on the binary of v2.1-alpha.39: what may have no value is taken --
/// the variable, the name that the script builds, the member, the item, the
/// call, the assignment, the word `unset`, the reference of a member, the
/// object and the array that are written, a function and a spread. The value
/// that is written, the operator and the increment are refused. The assignment
/// of a variable is taken when it writes and refused when it compounds -- the
/// `y := 1` is taken and the `y += 1` is not -- and the assignment of a member
/// or of an item is taken whatever its operator is. The reference of a member
/// is taken and the reference of a variable is not.
pub(super) fn the_argument_of_is_set_may_be_unset(node: &Node) -> bool {
    match node {
        Node::Var { .. }
        | Node::VarRef { .. }
        | Node::DynamicName { .. }
        | Node::Unset { .. }
        | Node::Property { .. }
        | Node::Index { .. }
        | Node::Call { .. }
        | Node::MethodCall { .. }
        | Node::MethodCallByKey { .. }
        | Node::CallValue { .. }
        | Node::CallDynamic { .. }
        | Node::ConcatCall { .. }
        | Node::AssignProperty { .. }
        | Node::AssignIndex { .. }
        | Node::ArrayLiteral { .. }
        | Node::ObjectLiteral { .. }
        | Node::Lambda { .. }
        | Node::Spread { .. } => true,
        Node::Assign { op, .. } | Node::AssignDynamic { op, .. } => *op == AssignOp::Set,
        // Measured on the binary of v2.1-alpha.39: the ternary is the operand
        // of its other arm -- the `IsSet(y ? 1 : z)` and the `IsSet(y ? 1 :
        // z?)` are taken, and the `IsSet(y ? 1 : 2)` is not.
        Node::Ternary { otherwise, .. } => the_argument_of_is_set_may_be_unset(otherwise),
        Node::Unary {
            op: UnaryOp::Address,
            operand,
            ..
        } => matches!(
            operand.as_ref(),
            Node::Property { .. } | Node::Index { .. }
        ),
        // Measured on the binary of v2.1-alpha.39: the argument that carries a
        // mark is the operand of the mark -- the `IsSet(-y?)`, the
        // `IsSet(!y?)`, the `IsSet(not y?)` and the `IsSet(++y?)` are the
        // operand `y`, the `IsSet(y + z?)` and the `IsSet(y is Integer?)` are
        // the operand `z` and the operand `Integer`, and the `IsSet(new Map()?)`
        // is the object that is made. An expression that comes out of a
        // parenthesis is the value that is written.
        Node::Maybe { value, .. } => {
            the_operand_of_the_mark_may_be_unset(the_operand_of_the_mark(value))
        }
        Node::Expression { value, .. } => the_argument_of_is_set_may_be_unset(value),
        Node::Group { items, .. } => {
            items.last().is_some_and(the_argument_of_is_set_may_be_unset)
        }
        _ => false,
    }
}

/// The operand that the mark `?` binds to.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the mark that
/// follows an expression is the mark of the last operand of it -- the `y + z?`
/// is the sum of `y` and of the name `z` that may be absent, the `y is
/// Integer?` is the `is` of `y` and of the name `Integer` that may be absent,
/// and the `y ? 1 : z?` is the ternary whose other arm is the name `z` that
/// may be absent. The operator that comes before the mark binds looser than
/// the mark, and the parenthesis does not: the operand of the mark is the one
/// that is written last, and a parenthesis around it makes it a value that the
/// mark does not take.
///
/// The increment and the decrement that come after a name bind tighter than
/// the mark -- the `y++?` is the increment of `y` and not the mark of the name
/// -- and every other operator with one side takes the mark of its operand:
/// the `-y?` is the negation of the name `y` that may be absent.
pub(super) fn the_operand_of_the_mark(node: &Node) -> &Node {
    match node {
        Node::Binary { right, .. } => the_operand_of_the_mark(right),
        Node::Ternary { otherwise, .. } => the_operand_of_the_mark(otherwise),
        Node::Unary { op, operand, .. }
            if !matches!(op, UnaryOp::PostIncrement | UnaryOp::PostDecrement) =>
        {
            the_operand_of_the_mark(operand)
        }
        other => other,
    }
}

/// Whether the operand of the mark is a reference.
///
/// Measured on the binary of v2.1-alpha.39: the reference operator needs a
/// variable, and a mark after the reference makes the operand of the `&` one
/// that is not a variable. The reference is the last operand of the
/// expression here as well -- the `1 + &y?` is the sum of the one and of the
/// reference that may be absent -- and the increment and the decrement that
/// come after a name are not references.
pub(super) fn the_operand_of_the_mark_is_a_reference(node: &Node) -> bool {
    match node {
        Node::Binary { right, .. } => the_operand_of_the_mark_is_a_reference(right),
        Node::Ternary { otherwise, .. } => the_operand_of_the_mark_is_a_reference(otherwise),
        Node::Unary { op, operand, .. } => {
            if *op == UnaryOp::Address {
                true
            } else if matches!(op, UnaryOp::PostIncrement | UnaryOp::PostDecrement) {
                false
            } else {
                the_operand_of_the_mark_is_a_reference(operand)
            }
        }
        _ => false,
    }
}

/// Whether the operand of the mark is the name of a variable, the way the
/// v2.0.33 asks it.
///
/// Measured on the binary of v2.0.33: the name of a variable is taken, and so
/// is the name that the script builds with percent signs; the word `unset` is
/// not the name of a variable, whatever its spelling is. Nothing else is
/// taken: the member, the item, the call, the assignment, the operator, the
/// value that is written and the function are all refused.
pub(super) fn the_operand_of_the_mark_is_a_variable(node: &Node) -> bool {
    match node {
        Node::Var { .. } => !the_node_is_the_unset_keyword(node),
        Node::DynamicName { .. } => true,
        _ => false,
    }
}

/// Whether the mark follows an operand of an operator, and not the whole
/// expression that was read.
///
/// Measured on the binary of v2.0.33: the mark of `y + z?` is refused because
/// `z` is an operand of the `+`, and the mark of `-y?` because `y` is the
/// operand of the `-`. The arm of a ternary is an expression of its own -- the
/// `y ? 1 : z?` of the v2.0.33 loads -- so a ternary is not one of them.
pub(super) fn the_operand_of_the_mark_came_from_an_operator(node: &Node) -> bool {
    matches!(node, Node::Binary { .. } | Node::Unary { .. })
}

/// Whether the operand of the mark may have no value, the way the
/// v2.1-alpha.39 asks it.
///
/// Measured on the binary of v2.1-alpha.39: what may have no value is taken --
/// the variable, the name that the script builds, the member, the item, the
/// call, the word `unset`, the object that is made and the array that is
/// written, and a function. The value that is written, the operator, the
/// increment that comes after a name and the object that is written between
/// braces are refused.
pub(super) fn the_operand_of_the_mark_may_be_unset(node: &Node) -> bool {
    matches!(
        node,
        Node::Var { .. }
            | Node::DynamicName { .. }
            | Node::Property { .. }
            | Node::Index { .. }
            | Node::Call { .. }
            | Node::MethodCall { .. }
            | Node::MethodCallByKey { .. }
            | Node::CallValue { .. }
            | Node::CallDynamic { .. }
            | Node::ConcatCall { .. }
            | Node::New { .. }
            | Node::ArrayLiteral { .. }
            | Node::Lambda { .. }
            | Node::Maybe { .. }
    )
}

/// Whether a parenthesized group may carry a trailing `?` in v2.1
/// (`(unset)?`, `(x?.y)?`, `(x ?? unset)?`, unlike `(y)?`, `(o.x)?`, or `(&y)?`).
pub(super) fn the_grouped_inner_may_carry_a_mark(node: &Node) -> bool {
    match node {
        Node::Expression { value, .. } => the_grouped_inner_may_carry_a_mark(value),
        Node::Group { items, .. } => items.last().is_some_and(the_grouped_inner_may_carry_a_mark),
        Node::Maybe { .. } => true,
        Node::Property { target, .. }
        | Node::Index { target, .. }
        | Node::MethodCall { target, .. }
        | Node::MethodCallByKey { target, .. } => the_grouped_inner_may_carry_a_mark(target),
        Node::Binary {
            op: BinaryOp::Coalesce,
            right,
            ..
        } => the_grouped_inner_may_carry_a_mark(right),
        other => the_node_is_the_unset_keyword(other),
    }
}

/// The source of the statement that holds a token, from the token to the end
/// of it.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the text that the
/// refusal of the argument of `IsSet` names is the source from the `IsSet` to
/// the end of the line -- the comment of the line is not a part of it, and a
/// line that continues the statement is joined with a space. A line continues
/// the statement while a parenthesis or a bracket is open.
pub(super) fn the_source_of_the_rest_of_the_statement(parser: &Parser, start: usize) -> String {
    let mut end = start;
    let mut depth = 0usize;
    while end < parser.tokens.len() {
        let token = &parser.tokens[end];
        match token.kind {
            TokenKind::Newline | TokenKind::Eof if depth == 0 => break,
            TokenKind::Op => match token.value.as_str() {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                _ => {}
            },
            _ => {}
        }
        end += 1;
    }
    the_source_with_the_newlines_as_spaces(parser, start, end)
}

/// The operator of an assignment, if the word is one.
///
/// The operators are the ones of v2: `:=` writes, and the others write
/// the value of the operation with the one that is there.
pub(super) fn the_assignment_operator(value: &str) -> Option<AssignOp> {    Some(match value {
        ":=" => AssignOp::Set,
        "??=" => AssignOp::CoalesceSet,
        "+=" => AssignOp::Add,
        "-=" => AssignOp::Subtract,
        "*=" => AssignOp::Multiply,
        "/=" => AssignOp::Divide,
        "//=" => AssignOp::IntegerDivide,
        ".=" => AssignOp::Concat,
        "&=" => AssignOp::BitwiseAnd,
        "|=" => AssignOp::BitwiseOr,
        "^=" => AssignOp::BitwiseXor,
        "<<=" => AssignOp::ShiftLeft,
        ">>=" => AssignOp::ShiftRight,
        ">>>=" => AssignOp::ShiftRightUnsigned,
        _ => return None,
    })
}

