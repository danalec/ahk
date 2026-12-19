use super::*;

impl Parser {
    /// Whether the line that is not a command is an expression of the v1:
    /// the name is followed by `==`, or a `?` is among the tokens of the
    /// line. The `?` of a text is not one of them.
    pub(super) fn the_line_is_an_expression_of_the_v1(&self, name_at: usize) -> bool {
        let line = self
            .tokens
            .get(name_at)
            .map(|token| token.line)
            .unwrap_or(0);
        if let Some(next) = self.tokens.get(name_at + 1)
            && next.line == line && next.kind == TokenKind::Op && next.value == "==" {
                return true;
            }
        let mut at = name_at + 1;
        while let Some(token) = self.tokens.get(at) {
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof || token.line != line
            {
                break;
            }
            if token.kind == TokenKind::Op && (token.value == "?" || token.value == "??") {
                return true;
            }
            at += 1;
        }
        false
    }

    /// The text of the line of the script, the way the script wrote it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// text that the refusal of the v1 names is the text of the script, and
    /// not the name that the escape made: the `a`b"c` is refused with "This
    /// line does not contain a recognized action." and the text `a`b"c`, and
    /// the `a`b` with the text `a`b`.
    ///
    /// The comment that ends the line is not a part of the text, and the
    /// escape that comes before the comment flag is not a part of it either:
    /// the `a`b ; comment` is the text "a`b", and the `a`;b` is the text
    /// "a;b".
    ///
    /// The spaces of the script are a part of the text: the `a  b` is the text
    /// "a  b", and not the "a b" that the tokens of it say.
    ///
    /// The text begins at the column: the action of a hotkey of the v1 is not
    /// at the start of the line, and the `a::b, c` is the text "b, c".
    /// The text of the line and of the lines that continue it, the way the
    /// script wrote them.
    ///
    /// Measured on the binary of v1.1.37.02: the refusal of a line that holds
    /// no action names the line and the lines that continue it -- the `zzz` and
    /// the `, yyy` are the "zzz, yyy", the `zzz` and the `+ yyy` are the
    /// "zzz + yyy", and the `zzz` and an action are the "zzz". A continuation
    /// line that begins with the delimiter is joined without a space, and the
    /// whitespace at the start of it is not a part of the text.
    /// Binary-search the index of the first token whose `line == line` (tokens have
    /// monotonically non-decreasing `line` numbers).
    pub(super) fn first_token_on_line(&self, line: u32) -> Option<usize> {
        let idx = self.tokens.partition_point(|token| token.line < line);
        (self.tokens.get(idx).map(|token| token.line) == Some(line)).then_some(idx)
    }

    /// Binary-search the index of the last token whose `line == line`.
    pub(super) fn last_token_on_line(&self, line: u32) -> Option<usize> {
        let after = self.tokens.partition_point(|token| token.line <= line);
        after
            .checked_sub(1)
            .filter(|&idx| self.tokens[idx].line == line)
    }

    pub(super) fn the_text_of_the_line_and_of_the_lines_that_continue_it(
        &self,
        line: u32,
        from_column: u32,
    ) -> String {
        let mut text = self.the_text_of_the_line_as_the_script_wrote_it(line, from_column);
        if !self
            .dialect
            .the_starters_of_a_continuation_line_are_the_ones_of_the_v1()
        {
            return text;
        }
        // The tokens of this line end where the tokens of the line that comes
        // begin: a section that was merged into this line has no tokens of its
        // own, so the next token is the one of the line that comes after it.
        let Some(end_of_the_line) = self.last_token_on_line(line) else {
            return text;
        };
        let mut at = end_of_the_line + 1;
        loop {
            while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
                at += 1;
            }
            let Some(token) = self.tokens.get(at) else {
                break;
            };
            if !self.the_next_line_is_a_continuation_line_of_the_v1(at) {
                break;
            }
            let next_line = token.line;
            let delimiter = self.the_delimiter_of(next_line);
            let text_of_the_line = self.the_text_of_the_line_as_the_script_wrote_it(next_line, 1);
            let text_of_the_line = text_of_the_line.trim_start_matches([' ', '\t']);
            if !text_of_the_line.starts_with(delimiter) {
                text.push(' ');
            }
            text.push_str(text_of_the_line);
            while at < self.tokens.len() && self.tokens[at].line == next_line {
                at += 1;
            }
        }
        text
    }

    pub(super) fn the_text_of_the_line_as_the_script_wrote_it(&self, line: u32, from_column: u32) -> String {
        let Some(text) = self.lines.get(line.saturating_sub(1) as usize) else {
            return String::new();
        };
        let flag = self.the_comment_flag_of_the_line(line);
        let escape = self.the_escape_char_of_the_line(line);
        let characters: Vec<char> = text.chars().collect();
        let mut written = String::with_capacity(text.len());
        let mut index = 0;
        let mut escaped = false;
        while index < characters.len() {
            let character = characters[index];
            if escaped {
                // The character that the escape carries is a literal one,
                // and the comment flag is not a comment there.
                escaped = false;
                written.push(character);
                index += 1;
                continue;
            }
            if character == escape {
                if the_comment_flag_begins_at(&characters, index + 1, &flag) {
                    // The escape that comes before the comment flag is not a
                    // part of the text: the flag is a literal there.
                    escaped = true;
                    index += 1;
                    continue;
                }
                written.push(character);
                escaped = true;
                index += 1;
                continue;
            }
            // The comment flag begins a comment when it is at the start of the
            // line or when a space comes before it.
            if the_comment_flag_begins_at(&characters, index, &flag)
                && (index == 0 || matches!(characters[index - 1], ' ' | '\t'))
            {
                break;
            }
            written.push(character);
            index += 1;
        }
        let written: Vec<char> = written.chars().collect();
        let start = (from_column as usize).saturating_sub(1).min(written.len());
        written[start..].iter().collect::<String>().trim().to_string()
    }

    /// The row of the command of the v1 that has this name.
    pub(super) fn the_builtin_of_the_legacy_command(
        &self,
        name: &str,
    ) -> Option<&'static crate::builtins::Builtin> {
        crate::builtins::the_builtin_in_the_dialect(self.dialect, name)
    }

    /// Whether the text begins with the name of a command of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the text that
    /// comes after the parameters of a command that has a body is the action
    /// when it begins with the name of a command, and the last parameter of
    /// the command takes the rest of the line when it does not: the
    /// `IfInString, x, b, Nope, [yes], *` looks for the text
    /// "b, Nope, [yes], *" and runs nothing.
    pub(super) fn the_text_begins_with_a_command(&self, text: &str) -> bool {
        let name = text
            .trim()
            .split(|character: char| character == ',' || character.is_whitespace())
            .next()
            .unwrap_or("")
            .to_lowercase();
        if name.is_empty() {
            return false;
        }
        // Measured on the binary of v1.1.37.02: the `break`, the `continue`,
        // the `return` and the `goto` are commands of the v1, and the one
        // that is the action of a command that has a body is the statement
        // of the language: the `IfMsgBox, No, break` runs the break.
        if self.dialect.the_statement_is_a_command(&name) || name == "loop" {
            return true;
        }
        self.the_builtins_of_the_name(&name).iter().any(|builtin| {
            !self.dialect.the_command_has_to_be_a_command()
                || builtin.kind == crate::builtins::BuiltinKind::Command
        }) || self
            .dialect
            .the_builtin_of_the_extension(&name)
            .is_some_and(|builtin| {
                !self.dialect.the_command_has_to_be_a_command()
                    || builtin.kind == crate::builtins::BuiltinKind::Command
            })
    }
    /// The text of a command of the v1 that a refusal names.
    ///
    /// Measured on the binary of v1.1.37.02: the text is the
    /// text of the command, from the name of it to the end of the **first**
    /// parameter -- and the first one and no other, whatever the refusal is
    /// about: `StringReplace, out, a` names `StringReplace, out` when the
    /// command has too few parameters, and `StringReplace, out, , b` names it
    /// too when the second parameter is blank. The command that has no
    /// parameter names the name and the comma that comes after it, and the
    /// first parameter that is blank adds nothing to the text.
    pub(super) fn the_text_of_a_legacy_command(
        &self,
        name_at: usize,
        places: &[ThePlaceOfTheParameter],
    ) -> String {
        let Some(name) = self.tokens.get(name_at) else {
            return String::new();
        };
        let from = (name.line, name.column);
        let end = match places.first() {
            Some(place) => place.to,
            None => {
                // The command has no parameter: the text is the name and the
                // comma that comes after it.
                let comma = self.tokens.get(name_at + 1);
                let has_a_comma = comma
                    .map(|token| token.kind == TokenKind::Op && token.value == ",")
                    .unwrap_or(false);
                let after = if has_a_comma {
                    name_at + 2
                } else {
                    name_at + 1
                };
                match self.tokens.get(after) {
                    Some(token) => (token.line, token.column),
                    None => self.the_end_of_the_tokens(after),
                }
            }
        };
        self.the_source_between(from, end).trim_end().to_string()
    }

    /// The complaint of the number of the parameters of a command.
    ///
    /// Measured on the binary of v1.1.37.02: the complaint that
    /// names the command carries the text of the command, and the complaint
    /// that names the parameter that has to be there carries nothing else.
    pub(super) fn the_message_of_the_arity(
        &self,
        refusal: crate::dialect::TheRefusalOfTheArity,
        name_at: usize,
        places: &[ThePlaceOfTheParameter],
    ) -> String {
        match refusal {
            crate::dialect::TheRefusalOfTheArity::AtLeast { name, number } => format!(
                "\"{}\" requires at least {} parameter{}.\n     Specifically: {}",
                name,
                number,
                if number == 1 { "" } else { "s" },
                self.the_text_of_a_legacy_command(name_at, places),
            ),
            crate::dialect::TheRefusalOfTheArity::Required { number } => {
                format!("Parameter #{number} required")
            }
            // Measured on the binary of v1.1.37.02: the two
            // parameters that the command wants are named together: the
            // `MouseClickDrag, Left` is refused with "Parameter #4 and 5
            // required.".
            crate::dialect::TheRefusalOfTheArity::RequiredTogether { first, second } => {
                format!("Parameter #{first} and {second} required.")
            }
        }
    }

    /// The body of a command of the v1 that has a body.
    ///
    /// Measured on the binary of v1.1.37.02: the `IfInString`
    /// and the `IfMsgBox` have an action: the command that is on the same
    /// line, the block, or the statement of the next line. The `else` that
    /// comes after the action is the action of the other side.
    pub(super) fn parse_the_body_of_a_legacy_command(
        &mut self,
        name: String,
        mut parameters: Vec<String>,
        mut places: Vec<ThePlaceOfTheParameter>,
        line: u32,
    ) -> Result<Node, SyntaxError> {
        // The parameters of the command are the first ones, and the rest of
        // the line is the action that is on the same line.
        let own = self
            .the_builtin_of_the_legacy_command(&name)
            .map(|builtin| builtin.parameters.len())
            .unwrap_or(parameters.len());
        // Measured on the binary of v1.1.37.02: the text that
        // comes after the parameters of a command that has a body is the
        // action when it begins with the name of a command, and the last
        // parameter of the command takes the rest of the line when it does
        // not: the `IfInString, x, b, 1, FileAppend, [yes], *` looks for the
        // text "b, 1, FileAppend, [yes], *" and runs nothing.
        let mut otb_brace: Option<usize> = None;
        let action =
            if parameters.len() == own + 1 && parameters[own].trim() == "{" {
                otb_brace = places[own].tokens.map(|(s, _)| s);
                parameters.truncate(own);
                places.truncate(own);
                None
            } else if parameters.len() > own
                && self.the_text_begins_with_a_command(&parameters[own])
            {
                let action = parameters[own..].to_vec();
                parameters.truncate(own);
                Some(action)
            } else {
                if parameters.len() > own && own > 0 {
                    // The last parameter of the command takes the rest of the
                    // line, the way it does for every other command.
                    let from = places[own - 1].from;
                    let to = places.last().expect("the parameters are there").to;
                    let text = self.the_text_of_a_source_between(from, to).trim().to_string();
                    parameters.truncate(own);
                    places.truncate(own);
                    parameters[own - 1] = text.clone();
                    places[own - 1].text = text;
                    places[own - 1].to = to;
                }
                None
            };
        let own_parameters = parameters;
        // Measured on the binary of v1.1.37.02: the value of
        // the parameter of a command that has a body is checked when the
        // script loads, and the text that the check sees is the text that is
        // left of the line: the `IfMsgBox, OK, extra` is refused with
        // "Parameter #1 invalid." and the text "OK, extra".
        if let Some(refusal) = self
            .dialect
            .the_refusal_of_an_invalid_parameter(&name, &own_parameters)
        {
            return Err(self.error(refusal));
        }
        let body = match action {
            Some(action) => {
                // The first of the action is the name of the command, and the
                // places of the parameters come after it.
                let action_places = &places[own + 1..];
                // Measured on the binary of v1.1.37.02: the name of the
                // command of the action is the first word of it, and the text
                // that comes after it is the parameter of the command: the
                // `IfEqual, 1, 1, goto Foo` jumps to the label "Foo".
                let (first_word, the_rest) = the_first_word_of_an_action(&action[0]);
                // Measured on the binary of v1.1.37.02: the `break`, the
                // `continue`, the `return` and the `goto` are commands of the
                // v1, and the one that is the action of a command that has a
                // body is the statement of the language and not the call of a
                // command: the `IfMsgBox, No, break` runs the break.
                if first_word.eq_ignore_ascii_case("loop")
                    && let Some((loop_start, _)) = places.get(own).and_then(|p| p.tokens)
                {
                    self.position = loop_start;
                    vec![self.parse_loop()?]
                } else if self.dialect.the_statement_is_a_command(first_word) {
                    vec![self.the_statement_of_an_action(
                        first_word,
                        &action,
                        the_rest,
                        places.get(own),
                        action_places,
                        line,
                    )?]
                } else {
                    let action_name = first_word.to_lowercase();
                    let action_texts: Vec<&str> = if the_rest.is_empty() {
                        action[1..].iter().map(String::as_str).collect()
                    } else {
                        core::iter::once(the_rest)
                            .chain(action[1..].iter().map(String::as_str))
                            .collect()
                    };
                    let action_builtin = self.the_builtin_of_the_legacy_command(&action_name);
                    let action_subcommand = if action_name.eq_ignore_ascii_case("transform") {
                        action_texts.get(1).map(|text| (*text).to_string())
                    } else {
                        None
                    };
                    for (index, parameter) in action_texts.iter().enumerate() {
                        let is_a_name = action_builtin.is_some_and(|b| {
                            matches!(
                                b.parameters.get(index),
                                Some(
                                    crate::builtins::Parameter::Variable
                                        | crate::builtins::Parameter::Output
                                )
                            )
                        });
                        if is_a_name {
                            continue;
                        }
                        if self.the_parameter_wants_a_number_of(
                            &action_name,
                            index,
                            action_subcommand.as_deref(),
                        ) {
                            continue;
                        }
                        if let Some(refusal) = self
                            .dialect
                            .the_refusal_of_the_percent_sign_of_a_parameter(index + 1, parameter)
                        {
                            return Err(self.error(refusal));
                        }
                    }
                    let combined_places;
                    let target_places = if the_rest.is_empty() {
                        action_places
                    } else {
                        let mut list = Vec::with_capacity(1 + action_places.len());
                        let first_place = ThePlaceOfTheParameter {
                            text: the_rest.to_string(),
                            from: places[own].from,
                            to: places[own].to,
                            tokens: places[own].tokens.and_then(|(s, e)| {
                                if s + 1 < e {
                                    Some((s + 1, e))
                                } else {
                                    None
                                }
                            }),
                        };
                        list.push(first_place);
                        list.extend_from_slice(action_places);
                        combined_places = list;
                        &combined_places
                    };
                    // Measured on the binary of AutoHotkey v1.1.37.02: the
                    // parameter of the action that wants a number is read as
                    // an expression, and so is the one that begins with the
                    // percent sign and a space, and the v1 refuses the name of
                    // a variable of it that carries an illegal character: the
                    // `IfEqual, 1, 1, Sleep, a`b` is refused. The output
                    // variable of the action is not one: the
                    // `IfEqual, 1, 1, StringLen, % a`b, out` is refused with
                    // "Unexpected %".
                    let action_builtin = self.the_builtin_of_the_legacy_command(&action_name);
                    for (index, place) in target_places.iter().enumerate() {
                        let wants_a_number = self.the_parameter_wants_a_number_of(
                            &action_name,
                            index,
                            action_subcommand.as_deref(),
                        );
                        let is_an_expression = place.tokens.is_some_and(|(start, end)| {
                            self.the_parameter_begins_with_the_percent_and_the_space(start, end)
                        });
                        let is_an_output = action_builtin.is_some_and(|builtin| {
                            matches!(
                                builtin.parameters.get(index),
                                Some(crate::builtins::Parameter::Output)
                            )
                        });
                        if !wants_a_number && !(is_an_expression && !is_an_output) {
                            continue;
                        }
                        if let Some(error) = self
                            .the_refusal_of_the_name_of_an_expression_of_a_parameter(
                                place,
                                is_an_expression && !wants_a_number,
                            )
                        {
                            return Err(error);
                        }
                    }
                    let action_parameters =
                        self.the_parameters_of_a_legacy_command(&action_name, target_places)?;
                    vec![Node::LegacyCall {
                        name: action_name,
                        parameters: action_parameters,
                        line,
                    }]
                }
            }
            None => {
                if let Some(brace_pos) = otb_brace {
                    self.position = brace_pos;
                }
                self.parse_block(&name, line)?
            }
        };
        // The `else` is the action of the other side, and it comes after the
        // action of the command.
        let mut otherwise = Vec::new();
        self.skip_newlines();
        if self.the_else_comes_next() {
            // Measured on the binary of v1.1.37.02: the `else` that a
            // parenthesis follows with no space is a call to the function that
            // is named `else`, and the one that an operator of an assignment
            // follows is the name of a variable: neither of them is the other
            // side of the command.
            if self.the_parenthesis_is_glued_to_the_word() || self.the_else_is_the_name_of_a_variable()
            {
                return Ok(Node::LegacyIf(Box::new(LegacyIfNode {
                    name,
                    parameters: own_parameters,
                    body,
                    otherwise,
                    line,
                })));
            }
            self.next();
            // The `else` takes no parameter: what comes after it is the
            // statement of its body, and one comma may come between the two.
            otherwise = self.the_body_of_the_else_of_the_v1(line)?;
        }
        Ok(Node::LegacyIf(Box::new(LegacyIfNode {
            name,
            parameters: own_parameters,
            body,
            otherwise,
            line,
        })))
    }

    /// The statement of the v1 that is the action of a command that has a
    /// body: the `break`, the `continue`, the `return` and the `goto`.
    ///
    /// Measured on the binary of v1.1.37.02: the four are commands of the
    /// v1, and the one that is the action of a command that has a body is
    /// the statement of the language and not the call of a command: the
    /// `IfMsgBox, No, break` runs the break, and the `IfMsgBox, No, goto
    /// done` jumps to the label "done".
    ///
    /// The `break` and the `continue` of the v1 have no level: the level of
    /// them is the one, and the refusal of the one that is not inside of a
    /// loop is the one of the v1: "Break/Continue must be enclosed by a
    /// Loop."
    ///
    /// The `return` of the v1 reads the value of it before it refuses it,
    /// and the refusal of the one that is outside of a function is the one of
    /// the v1: "Return's parameter should be blank except inside a
    /// function."
    pub(super) fn the_statement_of_an_action(
        &mut self,
        name: &str,
        action: &[String],
        the_rest: &str,
        place_of_the_first: Option<&ThePlaceOfTheParameter>,
        places_of_the_rest: &[ThePlaceOfTheParameter],
        line: u32,
    ) -> Result<Node, SyntaxError> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "break" | "continue" => {
                let target = if !the_rest.is_empty() {
                    the_rest.trim()
                } else {
                    action.get(1).map(|text| text.trim()).unwrap_or("")
                };
                let level = if target.is_empty() {
                    1
                } else if let Ok(n) = target.parse::<u32>()
                    && n >= 1
                {
                    n
                } else {
                    let key = target.to_lowercase();
                    self.label_loops
                        .iter()
                        .rev()
                        .find(|(label, _, _)| *label == key)
                        .and_then(|(_, depth, names_a_loop)| {
                            (*names_a_loop && self.loops > *depth)
                                .then_some((self.loops - *depth) as u32)
                        })
                        .unwrap_or(1)
                };
                self.the_loop_of_the_break_or_the_continue(line, 1, level)?;
                if lower == "break" {
                    Ok(Node::Break { line, level })
                } else {
                    Ok(Node::Continue { line, level })
                }
            }
            "goto" => {
                // The name of the label is the text that comes after the name
                // of the command, and the text is the way the script wrote
                // it: the `goto Foo` names the label "Foo", and the `goto,
                // Foo` names it too.
                let label = if the_rest.is_empty() {
                    action.get(1).map(|text| text.trim().to_string())
                } else {
                    Some(the_rest.to_string())
                }
                .unwrap_or_default();
                Ok(Node::Goto { name: label, line })
            }
            _ => {
                // The `return` of the v1 carries an expression, and the
                // expression is the text that comes after the name of the
                // command.
                if !the_rest.is_empty() && !self.in_function {
                    return Err(SyntaxError {
                        message:
                            "Return's parameter should be blank except inside a function.".to_string(),
                        line,
                        column: 1,
                    });
                }
                let value = if !the_rest.is_empty() {
                    // The first token of the place is the name of the command,
                    // and the expression is the text of the tokens that come
                    // after it.
                    let started_with_unspaced_percent = place_of_the_first
                        .and_then(|p| p.tokens)
                        .and_then(|(start, end)| (start + 1 < end).then_some(start + 1))
                        .is_some_and(|idx| {
                            self.tokens.get(idx).is_some_and(|tok| {
                                tok.kind == TokenKind::Op && tok.value == "%"
                            }) && self.tokens.get(idx + 1).is_some_and(|next| !next.spaced)
                        });
                    self.the_expression_of_the_tokens(place_of_the_first, 1)
                        .map(|node| {
                            Box::new(Self::unwrap_v1_return_single_deref(
                                *node,
                                self.dialect.is_the_v1() && started_with_unspaced_percent,
                            ))
                        })
                } else {
                    let started_with_unspaced_percent = places_of_the_rest
                        .first()
                        .and_then(|p| p.tokens)
                        .and_then(|(start, end)| (start < end).then_some(start))
                        .is_some_and(|idx| {
                            self.tokens.get(idx).is_some_and(|tok| {
                                tok.kind == TokenKind::Op && tok.value == "%"
                            }) && self.tokens.get(idx + 1).is_some_and(|next| !next.spaced)
                        });
                    self.the_expression_of_the_tokens(places_of_the_rest.first(), 0)
                        .map(|node| {
                            Box::new(Self::unwrap_v1_return_single_deref(
                                *node,
                                self.dialect.is_the_v1() && started_with_unspaced_percent,
                            ))
                        })
                };
                Ok(Node::Return {
                    value,
                    tail: Vec::new(),
                    line,
                    fat_arrow: false,
                })
            }
        }
    }

    /// The expression of the tokens of a place, from the one that is at this
    /// place.
    ///
    /// The expression is the text of the tokens of the place, and the text
    /// that is not an expression is not one.
    pub(super) fn the_expression_of_the_tokens(
        &mut self,
        place: Option<&ThePlaceOfTheParameter>,
        from: usize,
    ) -> Option<Box<Node>> {
        let (start, end) = place?.tokens?;
        let start = start + from;
        if start >= end {
            return None;
        }
        let saved = self.position;
        self.position = start;
        let parsed = self.parse_expression();
        let after = self.position;
        self.position = saved;
        match parsed {
            Ok(node) if after == end => Some(Box::new(node)),
            _ => None,
        }
    }

    /// Whether the `else` of the v1 comes next.
    pub(super) fn the_else_comes_next(&self) -> bool {
        let Some(token) = self.tokens.get(self.position) else {
            return false;
        };
        let name = token.value.to_lowercase();
        name == "else" && self.dialect.the_command_is_the_else(&name)
    }

    /// The refusal of the name of a variable in a parameter of the v1 that is
    /// read as an expression.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the parameter that
    /// wants a number is read as an expression when the script loads, and so is
    /// the parameter that begins with the percent sign and a space. The v1
    /// refuses every name of it that carries an illegal character -- the
    /// `Sleep, a`b`, the `Sleep, 1 + a`b`, the `Sleep, (a`b)`, the
    /// `Sleep, f(x, a`b)`, the `Random, x, a`b, 5`, the `EnvAdd, x, a`b`, the
    /// `FileAppend, % a`b, *` and the `FileAppend, % "a`"b", *` -- with "The
    /// following variable name contains an illegal character:" and the name
    /// between quotes, and the leftmost name that is not one is the one that is
    /// named: the `Sleep, a`b + c`d` is refused with the name "a<backspace>".
    ///
    /// The name that the percent signs hold is refused the same way: the
    /// `Sleep, %a`b%`, the `Sleep, a%a`b%`, the `Sleep, 1 %a`b%` and the
    /// `FileAppend, % %a`b%, *`. The name that a percent sign is glued to is a
    /// piece of a name that the script builds, and the v1 does not check it:
    /// the `Sleep, a`b%c%` and the `Sleep, %c%a`b` are scripts that load.
    pub(super) fn the_refusal_of_the_name_of_an_expression_of_a_parameter(
        &self,
        place: &ThePlaceOfTheParameter,
        the_point_is_a_letter_of_a_name: bool,
    ) -> Option<SyntaxError> {
        let (start, end) = place.tokens?;
        // Measured on the binary of v1.1.37.02: the v1 reads the parameter as
        // an expression and looks at its operands one after the other: the
        // point that a percent sign follows comes before the names that the
        // percent signs hold -- the `Sleep, a.b%c` is refused with "Ambiguous
        // or invalid use of "."." and the text from the first point to the end
        // of the operand --, and the percent sign that opens no name is
        // refused with the complaint of the percent sign.
        //
        // The parameter that wants a number is an expression only when the v1
        // says so: the `Sleep, %a-b%` is not one, and the whole parameter is
        // the name that the percent signs hold.
        let forced = place
            .text
            .strip_prefix('%')
            .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('\t'));
        let text = if forced {
            place.text[1..].trim_start()
        } else {
            place.text.as_str()
        };
        if self.dialect.is_the_v1()
            && (forced || the_v1_reads_the_text_as_an_expression(text))
            && let Some(refusal) = the_refusal_of_the_operands_of_an_expression(text)
        {
            return Some(SyntaxError {
                message: refusal,
                line: place.from.0,
                column: place.from.1,
            });
        }
        // The name that the percent signs hold.
        if let Some(refusal) = crate::v1::the_refusal_of_the_name_that_the_percent_signs_hold(
            &place.text,
            the_point_is_a_letter_of_a_name,
        ) {
            return Some(SyntaxError {
                message: refusal,
                line: place.from.0,
                column: place.from.1,
            });
        }
        // The names of the expression.
        for index in start..end {
            let token = &self.tokens[index];
            if token.kind != TokenKind::Name {
                continue;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: the name that
            // carries a percent sign is a text and not the name of a variable:
            // the `Sleep, a`%b` is a script that loads.
            if the_name_carries_a_percent_sign(&token.value) {
                continue;
            }
            // The name that a percent sign is glued to is a piece of a name
            // that the script builds, and the v1 does not check it.
            if self.the_name_is_glued_to_a_percent_sign(index, start, end) {
                continue;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: the single
            // quote of the v1 begins a symbol that is not an operand: the
            // `Sleep, a'b` and the `Sleep, 1'2` are refused with the character
            // that is illegal in an expression.
            if token.value.starts_with('\'') {
                return Some(self.the_error_of_the_illegal_character(index, true));
            }
            // Measured on the binary of v1.1.37.02: the backtick that the
            // escape carries is an illegal character in an expression, and
            // the complaint of the v1 names the symbol that begins at it:
            // the `Sleep, a``b` is refused with "`b" and the `Sleep,
            // a``b\c` with "`b\c".
            if self.dialect.the_escape_may_be_in_a_name() && token.value.contains('`') {
                return Some(self.the_error_of_the_escaped_backtick(index));
            }
            // The backslash is an illegal character in an expression, and the
            // complaint of the character comes before the one of the name: the
            // `Sleep, a`b\c` is refused with the symbol that begins at the
            // backslash.
            if let Some(error) = self.the_refusal_of_the_backslash(token) {
                return Some(error);
            }
            // Measured on the binary of v1.1.37.02: the v1 checks the length
            // of the name before it checks the letters of it -- the `Sleep,
            // <253 letters><backspace>` is refused with "Variable name too
            // long." and not with the illegal character of the name.
            if self.dialect.is_the_v1()
                && let Some(refusal) = the_refusal_of_the_length_of_a_name(&token.value)
            {
                return Some(SyntaxError {
                    message: refusal,
                    line: token.line,
                    column: token.column,
                });
            }
            if let Some(error) = self.the_refusal_of_the_name(token) {
                return Some(SyntaxError {
                    message: crate::v1::the_refusal_of_the_name_that_carries_an_illegal_character(
                        &token.value,
                    ),
                    line: error.line,
                    column: error.column,
                });
            }
        }
        None
    }

    /// Whether a percent sign is glued to the token at this place of a
    /// parameter.
    pub(super) fn the_name_is_glued_to_a_percent_sign(&self, index: usize, start: usize, end: usize) -> bool {
        let token = &self.tokens[index];
        let is_a_percent_sign = |other: &Token| other.kind == TokenKind::Op && other.value == "%";
        let before = index > start
            && self
                .tokens
                .get(index - 1)
                .is_some_and(|other| is_a_percent_sign(other) && !token.spaced);
        let after = index + 1 < end
            && self
                .tokens
                .get(index + 1)
                .is_some_and(|other| is_a_percent_sign(other) && !other.spaced);
        before || after
    }

    /// The parameters of a command of the v1: the texts that the commas
    /// separate, and the expressions of the ones that want a number.
    ///
    /// Measured on the binary of v1.1.37.02: the parameter that
    /// wants a number is an expression -- the `Sleep, 100+50` waits for a
    /// hundred and fifty milliseconds -- and the others are texts.
    pub(super) fn the_parameters_of_a_legacy_command(
        &mut self,
        name: &str,
        places: &[ThePlaceOfTheParameter],
    ) -> Result<Vec<crate::ast::LegacyParameter>, SyntaxError> {
        // The sub-command of the `Transform` decides whether its third and
        // fourth parameters are expressions (`script.cpp`, `ArgIsNumeric`):
        // the `Asc`, the `Deref` and the `Html` read their text as it is.
        let transform_subcommand = if name.eq_ignore_ascii_case("transform") {
            places.get(1).map(|place| place.text.clone())
        } else {
            None
        };
        let mut parameters = Vec::with_capacity(places.len());
        for (index, place) in places.iter().enumerate() {
            let wants_a_number = self.the_parameter_wants_a_number_of(
                name,
                index,
                transform_subcommand.as_deref(),
            );
            // Measured on the binary of v1.1.37.02: the number that the
            // script wrote is the text as it is -- the `Abs, "-5.50"` is
            // "5.50", and the `Random, x, 0.0, 1.0` reads its bounds as
            // floats: the v1 makes the argument that holds only a number a
            // non-expression again (`script.cpp`, the handling of a pure
            // numeric argument).
            let keep_a_numeric_literal = wants_a_number
                && self.dialect.is_the_v1()
                && crate::v1::the_number_of_a_text(&place.text).is_some();
            match self.the_expression_of_a_parameter(
                name,
                index,
                place,
                wants_a_number,
                keep_a_numeric_literal,
            )? {
                Some(node) => parameters.push(crate::ast::LegacyParameter::Expression(node)),
                None => parameters.push(crate::ast::LegacyParameter::Text(place.text.clone())),
            }
        }
        Ok(parameters)
    }

    /// Whether the parameter at this place of a command of the v1 wants a
    /// number.
    ///
    /// The `Transform` reads the text of its sub-command to know whether its
    /// third and fourth parameters are numeric expressions; the other
    /// commands have the table of the dialect.
    pub(super) fn the_parameter_wants_a_number_of(
        &self,
        name: &str,
        index: usize,
        subcommand: Option<&str>,
    ) -> bool {
        if name.eq_ignore_ascii_case("transform")
            && let Some(subcommand) = subcommand
        {
            return crate::v1::the_transform_wants_a_number(subcommand, index);
        }
        self.dialect.the_parameter_wants_a_number(name, index)
    }

    /// The expression of a parameter of a command of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the parameter that
    /// wants a number is an expression -- the `Sleep, 100+50` waits for a
    /// hundred and fifty milliseconds, and the `Random, x, n, n` reads the
    /// variable `n` -- and a parameter that is not an expression is the number
    /// zero: the `Exit, 100abc` is zero, and the `Exit, 1+` is zero too.
    ///
    /// The percent sign is the substitution of the v1, and the text that comes
    /// out of it is a text and not an expression: the `Exit, %n%+50` is fifty
    /// and not a hundred.
    pub(super) fn the_expression_of_a_parameter(
        &mut self,
        name: &str,
        index: usize,
        place: &ThePlaceOfTheParameter,
        wants_a_number: bool,
        keep_a_numeric_literal: bool,
    ) -> Result<Option<Node>, SyntaxError> {
        // The parameter that is blank is not the number zero, and it stays
        // the empty text: the `StringMid, out, in, 4, , L` leaves the
        // count out, and the binary takes the count that is left out as
        // the start of the L mode and the count zero as the empty text.
        // Measured on the binary of v1.1.37.02.
        if place.text.trim().is_empty() {
            return Ok(None);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // percent sign and a space in front of a parameter force it to be an
        // expression: the `FileAppend, % "hello", *` writes "hello", and the
        // `FileAppend, % n, *` writes the number of the variable.
        if let Some(node) = self.the_expression_of_the_percent_and_the_space(place)? {
            return Ok(Some(node));
        }
        // The parameter that wants a number is an expression, and the others
        // are texts.
        if !wants_a_number {
            return Ok(None);
        }
        // The piece of a text that the v1 cuts in the middle is not an
        // expression: it has no tokens.
        let Some((start, end)) = place.tokens else {
            return Ok(None);
        };
        // The number that the script wrote is the text as it is: the v1
        // turns the argument that holds only a number back into a text.
        if keep_a_numeric_literal && crate::v1::the_number_of_a_text(&place.text).is_some() {
            return Ok(None);
        }
        // The substitution of the v1 is a text.
        if self.the_verbatim_source(start, end).contains('%') {
            return Ok(None);
        }
        // The expression is read from the tokens of the parameter.
        let saved = self.position;
        self.position = start;
        let parsed = self.parse_expression();
        let after = self.position;
        self.position = saved;
        let line = self.tokens.get(start).map(|token| token.line).unwrap_or(0);
        match parsed {
            // The expression is the whole parameter.
            Ok(node) if after == end => Ok(Some(node)),
            // The parameter that keeps its text is not an expression, and the
            // v1 reads the text of it: the amount of the `EnvAdd` that is
            // "5abc" is not a number.
            _ if self.dialect.the_parameter_keeps_its_text(name, index) => Ok(Some(Node::Literal {
                value: crate::ast::LiteralValue::Text("".into()),
                line,
            })),
            // The parameter is not an expression, and the v1 reads it as the
            // number zero.
            _ => Ok(Some(Node::Literal {
                value: crate::ast::LiteralValue::Integer(0),
                line,
            })),
        }
    }

    /// The expression of a parameter that is written with a percent sign and a
    /// space in front of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// percent sign and a space in front of a parameter of a command of the v1
    /// force it to be an expression: the `FileAppend, % "hello", *` writes
    /// "hello", and the `FileAppend, % n, *` writes the number of the
    /// variable.
    pub(super) fn the_expression_of_the_percent_and_the_space(
        &mut self,
        place: &ThePlaceOfTheParameter,
    ) -> Result<Option<Node>, SyntaxError> {
        let Some((start, end)) = place.tokens else {
            return Ok(None);
        };
        // The percent sign is the first token of the parameter, and the space
        // is the one that comes after it.
        let Some(percent) = self.tokens.get(start) else {
            return Ok(None);
        };
        if percent.kind != TokenKind::Op || percent.value != "%" {
            return Ok(None);
        }
        let Some(after) = self.tokens.get(start + 1) else {
            return Ok(None);
        };
        if !after.spaced {
            return Ok(None);
        }
        // The expression is the text that comes after the percent sign.
        let saved = self.position;
        self.position = start + 1;
        let parsed = self.parse_expression();
        let after = self.position;
        self.position = saved;
        match parsed {
            Ok(node) if after == end => Ok(Some(node)),
            Err(error) if error.message.starts_with("Unsupported method call syntax.") => Err(error),
            _ => Ok(None),
        }
    }

    /// The place of each parameter of a command of the v1.
    ///
    /// The place of a parameter is the place of the tokens that it is made
    /// of: the first one and the one that comes after it. The refusal of
    /// the v1 names the text of the command, and the text is the text of
    /// the script.
    pub(super) fn the_places_of_the_parameters_of_a_legacy_command(
        &mut self,
    ) -> Result<Vec<(usize, usize)>, SyntaxError> {
        let mut places = Vec::new();
        let mut start = self.position;
        loop {
            let end = self.the_end_of_a_parameter(start);
            places.push((start, end));
            // The parser is after the parameter, and the comma that
            // separates it from the next one comes after that.
            self.position = end;
            if end >= self.tokens.len() {
                break;
            }
            let token = &self.tokens[end];
            if token.kind != TokenKind::Op || token.value != self.the_delimiter_of(token.line) {
                break;
            }
            self.position = end + 1;
            start = self.position;
        }
        Ok(places)
    }

    /// The places of the parameters of a command of the v1, cut the way the
    /// v1 cuts them.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 cuts the text of a parameter at the commas, and the quotes and the
    /// groups of parentheses do not hold the comma back: the `FileAppend,
    /// "a,b", *` has three parameters -- `"a`, `b"` and `*` -- and the v1
    /// refuses it with "Parameter #3 invalid.".
    ///
    /// The parameter that wants a number is an expression, and there the
    /// comma that is inside a text or inside a group does not separate.
    ///
    /// The percent sign and the space in front of a parameter force it to
    /// be an expression, and there the comma that is inside a group does
    /// not separate it either.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `FileAppend, % StrLen("abc") ", hello", *` writes "3, hello": the
    /// parameter is one, and the comma that is inside the group of the
    /// call does not separate it. The tree cut the parameter at the comma
    /// that is inside the group, and the name of the file became the
    /// options of the write: the write was refused with "Invalid option."
    pub(super) fn the_cut_places_of_the_parameters_of_a_legacy_command(
        &self,
        name: &str,
        places: &[(usize, usize)],
    ) -> Vec<ThePlaceOfTheParameter> {
        let transform_subcommand = if name.eq_ignore_ascii_case("transform") {
            places
                .get(1)
                .map(|(start, end)| self.the_place_of_the_tokens(*start, *end).text)
        } else {
            None
        };
        let mut cut = Vec::with_capacity(places.len());
        for (index, (start, end)) in places.iter().enumerate() {
            // The parameter that wants a number is an expression, and the
            // comma that is inside a text or inside a group does not
            // separate it.
            if self.the_parameter_wants_a_number_of(name, index, transform_subcommand.as_deref()) {
                cut.push(self.the_place_of_the_tokens(*start, *end));
                continue;
            }
            // The percent sign and the space in front of a parameter force
            // it to be an expression, and the group of a call does not
            // hold the comma back.
            if self.the_parameter_begins_with_the_percent_and_the_space(*start, *end) {
                cut.push(self.the_place_of_the_tokens(*start, *end));
                continue;
            }
            cut.extend(self.the_pieces_of_a_text_parameter(*start, *end));
        }
        cut
    }

    /// The number of the parameters that the `MsgBox` of the v1 keeps when it
    /// takes the modes of its parameters: `None` when it parses them as they
    /// are written.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the handling of the `MsgBox`): with one delimiter or
    /// less, or with a first parameter that is not a pure number, every comma
    /// of the first parameter is literal; with four parameters whose fourth
    /// is neither blank nor a pure number nor a deref that is followed by
    /// nothing but a number, and with more, the parameters from the fourth on
    /// are a part of the third unless the third is an expression.
    pub(super) fn the_number_of_the_parameters_of_a_msgbox(
        &self,
        cut: &[ThePlaceOfTheParameter],
    ) -> Option<usize> {
        let delimiters = cut.len().saturating_sub(1);
        if delimiters == 0 {
            return Some(1);
        }
        // Measured on the binary of v1.1.37.02: the v1 reads the text of the
        // parameter with its escapes before it asks whether it is a number --
        // the `MsgBox, `1, T, hello, 2` takes the timeout, and so does the
        // `MsgBox, 0, T, hello, 0.00`1` and the `0.00\1` of a
        // `#EscapeChar \`, and the `MsgBox, 0, T, hello, 1`x` is a part of the
        // text. The texts of the parameters are read with the backtick as the
        // escape character, whatever the line carries.
        let first = crate::v1::the_escapes_of_the_v1(&cut[0].text);
        let first_trimmed = first.trim_start_matches([' ', '\t']);
        let first_is_forced_expr = {
            let mut chars = first_trimmed.chars();
            matches!(chars.next(), Some('%'))
                && matches!(chars.next(), Some(' ') | Some('\t'))
        };
        let first_is_deref_number = first_trimmed
            .strip_prefix('%')
            .and_then(|rest| rest.find('%').map(|end| &rest[end + 1..]))
            .is_some_and(the_text_is_a_pure_number);
        if !the_text_is_a_pure_number(&first) && !first_is_forced_expr && !first_is_deref_number {
            return Some(1);
        }
        if delimiters == 3 {
            let fourth = crate::v1::the_escapes_of_the_v1(cut[3].text.trim());
            if fourth.is_empty()
                || the_text_is_a_pure_number_or_a_float(&fourth)
                || the_text_after_the_first_deref_is_a_number(&fourth)
            {
                return None;
            }
            return Some(3);
        }
        if delimiters > 3 {
            let third = cut[2].text.trim_start();
            let mut characters = third.chars();
            let is_an_expression = matches!(characters.next(), Some('%'))
                && matches!(characters.next(), Some(' ') | Some('\t'));
            if is_an_expression {
                return None;
            }
            return Some(3);
        }
        None
    }

    /// Whether the parameter begins with the percent sign and the space that
    /// force it to be an expression.
    ///
    /// The percent sign is the first token of the parameter, and the space is
    /// the one that comes after it.
    pub(super) fn the_parameter_begins_with_the_percent_and_the_space(
        &self,
        start: usize,
        end: usize,
    ) -> bool {
        let Some(percent) = self.tokens.get(start) else {
            return false;
        };
        if percent.kind != TokenKind::Op || percent.value != "%" {
            return false;
        }
        let Some(after) = self.tokens.get(start + 1) else {
            return false;
        };
        after.spaced && start + 1 < end
    }

    /// The place of a parameter that is a whole range of tokens.
    pub(super) fn the_place_of_the_tokens(&self, start: usize, end: usize) -> ThePlaceOfTheParameter {
        let text = self.the_text_of_a_parameter(start, end);
        let from = self
            .tokens
            .get(start)
            .map(|token| (token.line, token.column))
            .unwrap_or((0, 0));
        // The text of a parameter is read with the escape character of its
        // line.
        let text = self.the_text_with_the_escape_of_the_line(&text, from.0);
        ThePlaceOfTheParameter {
            text: text.trim().to_string(),
            from,
            to: self.the_end_of_the_tokens(end),
            tokens: Some((start, end)),
        }
    }

    /// The pieces of a parameter of a command of the v1 that is a text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 cuts the text of a parameter at the commas, and the quotes and the
    /// groups do not hold the comma back: the `FileAppend, "a,b", *` has
    /// three parameters -- `"a`, `b"` and `*` -- and the v1 refuses it with
    /// "Parameter #3 invalid.". The escape holds the comma back: the
    /// `FileAppend, a`,b, *` is the text "a,b" and not two parameters.
    ///
    /// The piece of a text is not a range of tokens, and it has none: the
    /// expression of a parameter is not read from it.
    pub(super) fn the_pieces_of_a_text_parameter(
        &self,
        start: usize,
        end: usize,
    ) -> Vec<ThePlaceOfTheParameter> {
        let text = if start >= end {
            self.the_source_of_a_parameter_without_tokens(start, end)
        } else {
            self.the_text_of_a_parameter(start, end)
        };
        let from = self
            .tokens
            .get(start)
            .map(|token| (token.line, token.column))
            .unwrap_or((0, 0));
        // The comma that the escape of the line carries does not separate the
        // parameters: with a `#EscapeChar \` the `FileAppend, a\, b, *` is the
        // text "a, b" and not two parameters.
        let escape = self.the_escape_char_of_the_line(from.0);
        let chars: Vec<char> = text.chars().collect();
        let mut cuts = Vec::new();
        let mut index = 0usize;
        while index < chars.len() {
            if chars[index] == escape {
                // The escape holds the comma back, and the character that it
                // carries is not a part of the text that is read.
                index += 2;
                continue;
            }
            if chars[index] == ',' {
                cuts.push(index);
            }
            index += 1;
        }
        if cuts.is_empty() {
            // The text of a parameter is read with the escape character of its
            // line.
            let text = self.the_text_with_the_escape_of_the_line(&text, from.0);
            return vec![ThePlaceOfTheParameter {
                text: text.trim().to_string(),
                from,
                to: self.the_end_of_the_tokens(end),
                tokens: Some((start, end)),
            }];
        }
        let mut pieces = Vec::with_capacity(cuts.len() + 1);
        let mut begin = 0usize;
        for cut in cuts {
            let piece: String = chars[begin..cut].iter().collect();
            let piece = self.the_text_with_the_escape_of_the_line(&piece, from.0);
            pieces.push(ThePlaceOfTheParameter {
                text: piece.trim().to_string(),
                from: (from.0, from.1 + begin as u32),
                to: (from.0, from.1 + cut as u32),
                tokens: None,
            });
            begin = cut + 1;
        }
        let piece: String = chars[begin..].iter().collect();
        let piece = self.the_text_with_the_escape_of_the_line(&piece, from.0);
        pieces.push(ThePlaceOfTheParameter {
            text: piece.trim().to_string(),
            from: (from.0, from.1 + begin as u32),
            to: self.the_end_of_the_tokens(end),
            tokens: None,
        });
        pieces
    }

    /// The place where a range of tokens ends: the line and the column.
    pub(super) fn the_end_of_the_tokens(&self, end: usize) -> (u32, u32) {
        let Some(last) = self.tokens.get(end.saturating_sub(1)) else {
            return (0, 0);
        };
        let Some(line) = self.lines.get(last.line as usize - 1) else {
            return (last.line, last.column);
        };
        let chars: Vec<char> = line.chars().collect();
        let to = match self.tokens.get(end) {
            Some(next) if next.line == last.line => next.column.saturating_sub(1) as usize,
            _ => chars.len(),
        };
        (last.line, to as u32 + 1)
    }

    /// The source of the script between two places.
    ///
    /// The places are the line and the column: the line and the column of
    /// the first character, and the line and the column of the end of it, the
    /// end being outside of it.
    pub(super) fn the_source_between(&self, from: (u32, u32), to: (u32, u32)) -> String {
        if from.0 == to.0 {
            let Some(line) = self.lines.get(from.0 as usize - 1) else {
                return String::new();
            };
            let chars: Vec<char> = line.chars().collect();
            let start = from.1.saturating_sub(1) as usize;
            let end = to.1.saturating_sub(1) as usize;
            if start >= end || end > chars.len() {
                return String::new();
            }
            return chars[start..end].iter().collect();
        }
        // The text that goes from one line to the next: the lines of the
        // script, with the linefeed in the middle.
        let mut text = String::new();
        for line in from.0..=to.0 {
            let Some(source) = self.lines.get(line as usize - 1) else {
                continue;
            };
            let chars: Vec<char> = source.chars().collect();
            let start = if line == from.0 {
                from.1.saturating_sub(1) as usize
            } else {
                0
            };
            let end = if line == to.0 {
                to.1.saturating_sub(1) as usize
            } else {
                chars.len()
            };
            if start >= end || end > chars.len() {
                continue;
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.extend(chars[start..end].iter());
        }
        text
    }

    /// The legacy assignment of the v1: `x = 5`.
    ///
    /// Measured on the binary of v1.1.37.02: the right side
    /// of the legacy assignment is a text and not an expression. `x = 5 + 3`
    /// leaves `x` at "5 + 3", `x = "abc"` leaves it at `"abc"` with the
    /// quotes that were written, and `x = (5+3)` leaves it at "(5+3)".
    ///
    /// The text is the text of the script, and the spaces that come before
    /// it and the spaces that come after it are not a part of it.
    pub(super) fn parse_legacy_assignment(&mut self, name_token: Token) -> Result<Vec<Node>, SyntaxError> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the name of the
        // v1 may not carry an illegal character, and the target of the
        // legacy assignment is a variable: the `a"b" = 5` and the
        // `A\B = 1` are refused with the name of it.
        if let Some(refusal) = self.the_refusal_of_the_name(&name_token) {
            return Err(refusal);
        }
        // The equal sign is the one that assigns.
        self.next();
        let start = self.position;
        // The text of the legacy assignment is the rest of the line: the
        // comma that comes before the end of it is a part of the text, and
        // the line that comes after is a statement of its own.
        let mut end = start;
        while end < self.tokens.len() && self.tokens[end].kind != TokenKind::Newline {
            end += 1;
        }
        let mut text = self.the_verbatim_source(start, end);
        self.position = end;
        // Measured on the binary of AutoHotkey v1.1.37.02: the line that
        // begins with a comma continues the text of the legacy assignment:
        // the `SystemCursors = 32512IDC_ARROW,` and the `,32516IDC_UPARROW,`
        // that comes on the next line are one assignment, and the value of
        // it is the text of the two.
        while self.the_next_line_begins_with_a_comma()
            || (self.dialect.is_the_v1()
                && self.the_next_line_is_a_continuation_line_of_the_v1(self.position))
        {
            let is_comma = self.the_next_line_begins_with_a_comma();
            self.skip_newlines();
            let from = self.position;
            let mut to = from;
            while to < self.tokens.len() && self.tokens[to].kind != TokenKind::Newline {
                to += 1;
            }
            let cont = self.the_verbatim_source(from, to);
            let cont = cont.trim_start();
            if !is_comma && !text.is_empty() && !cont.is_empty() {
                text.push(' ');
            }
            text.push_str(cont);
            self.position = to;
        }
        // Measured on the binary of v1.1.37.02: the value of the legacy
        // assignment is read with the escape character of its line -- with a
        // `#EscapeChar \` the `x = a\b` is the text "`a<backspace>`".
        let raw = text.clone();
        let text = self.the_text_with_the_escape_of_the_line(&text, name_token.line);
        // Measured on the binary of v1.1.37.02: the value of the legacy
        // assignment that begins with the percent sign and a space is an
        // expression of the v1 and not a text -- the `x = % 1+1` leaves `x`
        // at 2, the `x = % f()` runs `f()`, the `x = % "ab"` leaves it at
        // `ab`, the `x = % y` reads the variable and the `x = %\t1+1` is 2 as
        // well. The percent signs of the operand are still the ones of a
        // parameter: the `x = % %` and the `x = % a%b` are refused with the
        // complaint of the percent sign and the operand, and the `x = % %%`
        // with "Empty variable reference (%%).".
        if self.dialect.is_the_v1()
            && crate::v1::the_text_is_an_expression_of_the_v1(text.trim())
        {
            let operand = raw.trim()[1..].trim_start().to_string();
            if let Some(refusal) = the_refusal_of_the_derefs_of_an_operand(&operand) {
                return Err(self.error_at(&name_token, refusal));
            }
            self.position = start;
            let value = self.the_expression_of_a_statement()?;
            self.end_of_statement()?;
            self.the_assignment_is_recorded(
                &name_token.value,
                AssignOp::Set,
                name_token.line,
                name_token.column,
                false,
            );
            return Ok(vec![Node::Assign {
                name: name_token.value,
                op: AssignOp::Set,
                value: Box::new(value),
                line: name_token.line,
            }]);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the value of the
        // legacy assignment is a parameter of the v1, and the percent sign of
        // it is checked when the script loads: the `x = 5 % 2` is refused with
        // "This parameter contains a variable name missing its ending percent
        // sign." and the text of the value.
        if let Some(refusal) = self
            .dialect
            .the_refusal_of_the_percent_sign_of_a_parameter(1, text.trim())
        {
            return Err(self.error_at(&name_token, refusal));
        }
        // The value that is an expression of the v1 -- the one that begins
        // with a percent sign and a space -- is not a text, and the refusal
        // of it names the operand of the percent sign: the `x = % %` is
        // refused with the operand "%".
        if let Some(refusal) = self.dialect
            .the_refusal_of_the_percent_sign_of_an_expression_of_a_legacy_assignment(
                text.trim(),
                &the_source_of_the_operand(self, start),
            )
        {
            return Err(self.error_at(&name_token, refusal));
        }
        self.end_of_statement()?;
        self.the_assignment_is_recorded(
            &name_token.value,
            AssignOp::Set,
            name_token.line,
            name_token.column,
            false,
        );
        Ok(vec![Node::LegacyAssign {
            name: name_token.value,
            text: text.trim().to_string(),
            line: name_token.line,
        }])
    }

    /// Legacy assignment (`=`) whose target is a dynamic variable name
    /// (`v%a%=abc`, `%a%%b%=Hi`, `%a%%c%=`).
    ///
    /// Measured on the binary of v1.1.37.02: the right-hand side is literal
    /// text to the end of the line (or a forced expression when it starts
    /// with `% `).
    pub(super) fn parse_legacy_dynamic_assignment(
        &mut self,
        pieces: Vec<DynamicPiece>,
        line: u32,
    ) -> Result<Vec<Node>, SyntaxError> {
        self.next();
        let value = if self.at_op(&["%"])
            && self.tokens.get(self.position + 1).is_some_and(|next| {
                next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
            }) {
            self.the_expression_of_a_statement()?
        } else {
            let start = self.position;
            let mut end = start;
            while end < self.tokens.len()
                && self.tokens[end].kind != TokenKind::Newline
                && self.tokens[end].kind != TokenKind::Eof
            {
                end += 1;
            }
            let text = self.the_verbatim_source(start, end).trim().to_string();
            self.position = end;
            Node::Literal {
                value: LiteralValue::Text(text.into()),
                line,
            }
        };
        self.end_of_statement()?;
        Ok(vec![Node::AssignDynamic {
            name: pieces,
            op: AssignOp::Set,
            value: Box::new(value),
            line,
        }])
    }

    /// The refusal of the name of the v1 that is not the name of a variable.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the v1 may not carry a quote, and the escape that the name
    /// carries is expanded before the name is looked at: the `x := a"b` and
    /// the `x := a`b` are refused the same way, and the complaint of the v1
    /// names the name that the escape made.
    ///
    /// The name of a variable of the v1 may carry a point: the `0.0 := 5`
    /// writes the variable "0.0", and the v1 does not refuse it.
    pub(super) fn the_refusal_of_the_name(&self, token: &Token) -> Option<SyntaxError> {
        self.the_refusal_of_the_text_of_a_name(&token.value, token.line, token.column)
    }

    /// The refusal of the name of the v1 that is not the name of a variable,
    /// when the name is a text and not a token.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// name of the legacy condition is the name of a variable, and the name
    /// of the v1 may not carry an illegal character: the `if a\b = 1` and the
    /// `if a\b in c` are refused with "The following variable name contains an
    /// illegal character:" and the name "a\b".
    pub(super) fn the_refusal_of_the_text_of_a_name(
        &self,
        name: &str,
        line: u32,
        column: u32,
    ) -> Option<SyntaxError> {
        if !self.dialect.the_name_may_not_carry_an_illegal_character() {
            return None;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // null ends the name in the v1, and the name that carries it is a
        // legal name of a variable: the `x := a`0` is a script that loads,
        // and the value of the variable is the empty text.
        if name.contains('\0') {
            return None;
        }
        if crate::v1::is_the_name_of_a_variable_that_may_carry_a_point(name) {
            return None;
        }
        Some(self.the_name_that_carries_a_quote(name, line, column))
    }

    /// The refusal of the name of the v1 that carries a quote.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// name of the v1 may not carry a quote, and the complaint of the v1
    /// names the name: "The following variable name contains an illegal
    /// character:" and the name between quotes.
    pub(super) fn the_name_that_carries_a_quote(&self, name: &str, line: u32, column: u32) -> SyntaxError {
        SyntaxError {
            message: crate::v1::the_refusal_of_the_name_that_carries_an_illegal_character(name),
            line,
            column,
        }
    }

    /// The complaint of the character that ends the name, when the character
    /// is illegal in an expression.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the v1
    /// reads the name and the character that ends it, and the complaint of the
    /// character comes before the complaint of the name: the `x := a`b;c` is
    /// refused with "The leftmost character above is illegal in an
    /// expression." and the symbol that begins at the semicolon, and the
    /// `x := a`b + 1;c` with the name.
    ///
    /// The character is the one that is glued to the name: the `x := a`b ;c` is
    /// refused with the name.
    pub(super) fn the_character_that_ends_the_name(&self) -> Option<SyntaxError> {
        let token = self.peek();
        if token.spaced {
            return None;
        }
        if !the_token_is_an_illegal_character(self.dialect, token) {
            return None;
        }
        Some(self.the_error_of_the_illegal_character(self.position, true))
    }

    /// Whether the backslash is an illegal character in an expression.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the
    /// backslash is not a letter of a name of the v2, and it is an illegal
    /// character in an expression: the `x := a\b` is refused with "Illegal
    /// character in expression." and the text that begins at it.
    ///
    /// The v1 has the backslash as a letter of a name: the `A\B := 1` is
    /// refused with the name "A\B".
    pub(super) fn the_backslash_is_an_illegal_character(&self) -> bool {
        !self.dialect.policy().lexer.the_backslash_is_a_letter_of_a_name
    }

    /// The refusal of the backslash that follows the expression.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the
    /// backslash that follows the name that the script builds is an illegal
    /// character in an expression, and the complaint of it comes before the
    /// one of the name that is not closed: the `x := %a\b%` is refused with
    /// "Illegal character in expression." and the text that begins at the
    /// backslash.
    ///
    /// The check is about the backslash alone: the hash and the semicolon
    /// are legal in the tail of the `if` of the v1, and the `if (1) #x` is a
    /// script that loads.
    pub(super) fn the_refusal_of_the_backslash_that_follows(&self) -> Option<SyntaxError> {
        let token = self.peek();
        if !self.the_backslash_is_an_illegal_character()
            || token.kind != TokenKind::Op
            || token.value != "\\"
        {
            return None;
        }
        Some(self.the_error_of_the_illegal_character(self.position, true))
    }

    /// The refusal of the backslash that is not a letter of a name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the backslash is a
    /// letter of a name where the name is not an expression, and it is an
    /// illegal character in an expression: the `x := a\b` is refused with
    /// "The leftmost character above is illegal in an expression." and the
    /// symbol that begins at the backslash.
    ///
    /// The name of the target of an assignment is not an expression: the
    /// `A\B := 1` is refused with "The following variable name contains an
    /// illegal character:" and the name "A\B".
    pub(super) fn the_refusal_of_the_backslash(&self, token: &Token) -> Option<SyntaxError> {
        if !self.dialect.policy().lexer.the_backslash_is_a_letter_of_a_name {
            return None;
        }
        if !token.value.contains('\\') {
            return None;
        }
        let column = the_column_of_the_backslash(self, token)?;
        Some(self.the_error_of_the_backslash(token, column))
    }

    /// The error of the backslash that is not a letter of a name.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the backslash is
    /// an illegal character in an expression, and the complaint of the v1
    /// names the symbol that begins at it: the `x := a\b` is the symbol
    /// "\b", and the `x := a\b.c` is the symbol "\b.c".
    pub(super) fn the_error_of_the_backslash(&self, token: &Token, column: u32) -> SyntaxError {
        let text = the_symbol_that_begins_at_the_column(self, token.line, column);
        let message = if self.dialect.the_illegal_character_says_the_leftmost() {
            format!(
                "The leftmost character above is illegal in an expression.\n     Specifically: {text}"
            )
        } else {
            format!("Illegal character in expression.\n     Specifically: {text}")
        };
        SyntaxError {
            message,
            line: token.line,
            column,
        }
    }

    /// The source of a parameter of a command of the v1 that has no tokens.
    ///
    /// Measured on the binary of v1.1.37.02: the text of a parameter of a
    /// command of the v1 is the text of the script, and the escape that it
    /// carries is a part of it: the `Loop, Parse, x, `n` separates the text
    /// at the linefeed, and not at every character of it.
    ///
    /// The lexer does not make a token of the escape that carries a space,
    /// and the parameter that is one escape has no token at all.  The text
    /// of it is the source of the script between the comma that comes
    /// before it and the end of it.
    pub(super) fn the_source_of_a_parameter_without_tokens(&self, start: usize, end: usize) -> String {
        let Some(before) = self.tokens.get(start.saturating_sub(1)) else {
            return String::new();
        };
        let Some(line) = self.lines.get(before.line as usize - 1) else {
            return String::new();
        };
        let chars: Vec<char> = line.chars().collect();
        // The column of the token is one-based: the character that comes
        // after the comma is the one that the column names.
        let from = before.column as usize;
        let to = match self.tokens.get(end) {
            Some(next) if next.line == before.line => next.column.saturating_sub(1) as usize,
            _ => chars.len(),
        };
        if from >= to || to > chars.len() {
            return String::new();
        }
        let text: String = chars[from..to].iter().collect();
        text.trim().to_string()
    }

    /// The source of a range of tokens, the way the script wrote it.
    ///
    /// The spaces that the script wrote are in it: `FileAppend, [  pad  ]`
    /// keeps the two spaces of the text, and the tokens alone would keep
    /// one.
    ///
    /// Measured on the binary of v1.1.37.02: the text of the
    /// legacy dialect is the text of the script.
    pub(super) fn the_verbatim_source(&self, start: usize, end: usize) -> String {
        let Some(first) = self.tokens.get(start) else {
            return String::new();
        };
        let Some(last) = self.tokens.get(end.saturating_sub(1)) else {
            return String::new();
        };
        // A text that goes from one line to the next is the text of the
        // tokens: the source of the script has a newline in the middle.
        if first.line != last.line {
            return the_source_of_the_tokens(self, start, end);
        }
        let Some(line) = self.lines.get(first.line as usize - 1) else {
            return the_source_of_the_tokens(self, start, end);
        };
        let chars: Vec<char> = line.chars().collect();
        let from = first.column.saturating_sub(1) as usize;
        // The end of the last token is the place of the token that comes
        // after it: the spaces between the two are not a part of it.
        let to = match self.tokens.get(end) {
            Some(next) if next.line == first.line => next.column.saturating_sub(1) as usize,
            _ => chars.len(),
        };
        if from >= to || to > chars.len() {
            return the_source_of_the_tokens(self, start, end);
        }
        let text: String = chars[from..to].iter().collect();
        text.trim_end().to_string()
    }

    /// The text of a parameter of a command, with the lines that continue it
    /// joined the way the dialect joins them.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the continuation line): the text of a parameter is the
    /// source of every line that carries a token of it, from the first token
    /// of the parameter on that line to the end of the parameter on it,
    /// trimmed at both ends; a space is written between two lines unless the
    /// one that comes begins with a comma; and the lines that carry no token
    /// of the parameter are not a part of it -- the blank ones, the lines of a
    /// comment, and the lines of a section that was merged into the line
    /// above it. The v2 keeps the newline.
    pub(super) fn the_text_of_a_parameter(&self, start: usize, end: usize) -> String {
        if !self.dialect.a_continuation_line_is_joined_with_a_space() {
            return self.the_verbatim_source(start, end);
        }
        let mut joined = String::new();
        let mut index = start;
        let mut the_line_that_was_read: Option<u32> = None;
        while index < end {
            let token = &self.tokens[index];
            index += 1;
            if token.kind == TokenKind::Newline || the_line_that_was_read == Some(token.line) {
                continue;
            }
            let line = token.line;
            the_line_that_was_read = Some(line);
            let from = token.column.saturating_sub(1) as usize;
            let piece = match self.tokens.get(end) {
                Some(next) if next.line == line => {
                    match self.lines.get(line as usize - 1) {
                        Some(text) => {
                            let chars: Vec<char> = text.chars().collect();
                            let to = next.column.saturating_sub(1) as usize;
                            if from < to && to <= chars.len() {
                                chars[from..to].iter().collect::<String>()
                            } else {
                                String::new()
                            }
                        }
                        None => String::new(),
                    }
                }
                _ => self.the_text_of_the_line_as_the_script_wrote_it(line, token.column),
            };
            let piece = piece.trim_matches([' ', '\t', '\r']);
            if piece.is_empty() {
                continue;
            }
            if !joined.is_empty() && !piece.starts_with(',') {
                joined.push(' ');
            }
            joined.push_str(piece);
        }
        joined
    }

    /// The source between two places, with the lines that continue one another
    /// joined the way the dialect joins them.
    pub(super) fn the_text_of_a_source_between(&self, from: (u32, u32), to: (u32, u32)) -> String {
        let text = self.the_source_between(from, to);
        if self.dialect.a_continuation_line_is_joined_with_a_space() && text.contains('\n') {
            return the_text_of_the_lines_that_continue(&text);
        }
        text
    }

    /// Whether the line of a command of the v1 continues on the next one.
    ///
    /// Measured on the binary of v1.1.37.02: the line of a
    /// command of the v1 continues when the line that comes begins with an
    /// operator, and not when it ends with a comma. The comma at the end of
    /// the line of `FileAppend, hello,` does not open a parameter, and the
    /// line that comes is a statement of its own.
    ///
    /// The increment and the decrement are not among the operators: the line
    /// that begins with one of them does not continue the one before it.
    pub(super) fn the_line_of_a_legacy_command_continues_at(&self, at: usize) -> bool {
        if self
            .dialect
            .the_starters_of_a_continuation_line_are_the_ones_of_the_v1()
        {
            return self.the_next_line_is_a_continuation_line_of_the_v1(at);
        }
        let mut index = at;
        while index < self.tokens.len() && self.tokens[index].kind == TokenKind::Newline {
            index += 1;
        }
        let Some(token) = self.tokens.get(index) else {
            return false;
        };
        if token.kind == TokenKind::Op && (token.value == "++" || token.value == "--") {
            return false;
        }
        the_token_is_an_operator(token)
    }

    /// Whether the line that comes is a continuation line, the way the v1
    /// reads it.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the switch of the first character of the line, and
    /// `CONTINUATION_LINE_SYMBOLS` of `script.h`): the starters are
    /// `< > = / | ^ , : . + - * & ! ? ~` and the words `and` and `or`; `::`,
    /// `++` and `--` are not among them; a `.` and a `?` want a space or a tab
    /// after them, or an `=`; a line that ends with a colon is not one unless
    /// it begins with a comma; and a line that carries `::` is a hotkey or a
    /// hotstring unless the two colons are inside a quoted text.
    pub(super) fn the_next_line_is_a_continuation_line_of_the_v1(&self, at: usize) -> bool {
        let mut index = at;
        while index < self.tokens.len() && self.tokens[index].kind == TokenKind::Newline {
            index += 1;
        }
        let Some(token) = self.tokens.get(index) else {
            return false;
        };
        let Some(line) = self.lines.get(token.line as usize - 1) else {
            return false;
        };
        let text = line.trim_matches([' ', '\t', '\r']);
        let mut iter = text.chars();
        let Some(first) = iter.next() else {
            return false;
        };
        let second = iter.next();
        let last = iter.next_back().or(second).unwrap_or(first);
        // A line that ends with a colon is a label, unless it begins with a
        // comma.
        if last == ':' && first != ',' {
            return false;
        }
        let is_a_space = |character: char| matches!(character, ' ' | '\t' | '\u{a0}');
        // The words `and` and `or`: a space follows them, and what comes
        // after that space is not an operator.
        if first.eq_ignore_ascii_case(&'a') || first.eq_ignore_ascii_case(&'o') {
            let word = if first.eq_ignore_ascii_case(&'a') {
                "and"
            } else {
                "or"
            };
            if !text.is_char_boundary(word.len()) || !text[..word.len()].eq_ignore_ascii_case(word)
            {
                return false;
            }
            let mut after = text[word.len()..].chars();
            match after.next() {
                Some(character) if is_a_space(character) => {}
                _ => return false,
            }
            let next = text[word.len()..]
                .trim_start_matches([' ', '\t', '\u{a0}'])
                .chars()
                .next();
            return match next {
                Some(character) => {
                    !matches!(character, '<' | '>' | '=' | '/' | '|' | '^' | ',' | ':')
                }
                None => false,
            };
        }
        if !matches!(
            first,
            '<' | '>' | '=' | '/' | '|' | '^' | ',' | ':' | '.' | '+' | '-' | '*' | '&' | '!' | '?'
                | '~'
        ) {
            return false;
        }
        // `::`, `++` and `--` are not continuation lines.
        if matches!(first, ':' | '+' | '-') && second == Some(first) {
            return false;
        }
        // A `.` and a `?` want a space or a tab after them, or an `=`.
        if matches!(first, '.' | '?') {
            match second {
                Some(character) if is_a_space(character) || character == '=' => {}
                _ => return false,
            }
        }
        // The hotkey or the hotstring that the line carries.
        let Some(flag) = text.find("::") else {
            return true;
        };
        if first == ':' {
            // A hotstring: every character up to the colon is an option.
            return !text[1..flag].chars().all(|character| {
                character.is_alphanumeric() || matches!(character, '?' | '*' | '-' | ' ' | '\t')
            });
        }
        if first == ',' {
            // What follows the comma is not `::`, and the three characters
            // that end where it begins are not the composite delimiter ` & `.
            let after = text[1..].trim_start_matches([' ', '\t']);
            if after.starts_with("::") {
                return false;
            }
            let before = &text[1..text.len() - after.len()];
            if after.starts_with("& ") && before.ends_with(' ') {
                return false;
            }
            return true;
        }
        // The two colons are inside a quoted text when a quote comes before
        // them and a quote comes after them.
        text[..flag].contains('"') && text[flag + 2..].contains('"')
    }

    /// Whether the comma of this token is the one that an escape carries.
    ///
    /// Measured on the binary of v1.1.37.02: the `FileAppend, a`,b, *` is the
    /// text "a,b" -- the comma does not separate the parameters of a command
    /// --, and in an expression the same escape is a comma: the `(1`, 2)` is
    /// 1 and the `f(1`, 2)` passes two arguments. The lexer makes a comma token
    /// of it whose column is the column of the escape, and that is what tells
    /// the parameter of a command from the expression.
    ///
    /// Measured on the binary of v1.1.37.02: the escape is the one of the line
    /// -- with a `#EscapeChar \` the `FileAppend, a\,b, *` is the text "a,b".
    pub(super) fn the_comma_is_escaped(&self, index: usize) -> bool {
        let Some(token) = self.tokens.get(index) else {
            return false;
        };
        let Some(line) = self.lines.get(token.line as usize - 1) else {
            return false;
        };
        let escape = self.the_escape_char_of_the_line(token.line);
        // The column is one-based, and it names the escape that carries the
        // comma; a comma that separates parameters is at its own place.
        if line.chars().nth(token.column.saturating_sub(1) as usize) == Some(escape) {
            return true;
        }
        // Measured on the binary of v1.1.37.02: the line of a command that
        // ends with the escape carries the first character of the line that
        // continues it -- the v1 joins the lines before it reads the escapes,
        // so the `FileAppend, a`` and the `, *` that comes after it are the
        // one parameter "a, *" and the command writes nothing.
        self.the_escape_of_the_line_above_carries_the_line(index, escape)
    }

    /// Whether the escape that ends the line above the line of this token
    /// carries the first character of the line of the token.
    ///
    /// Measured on the binary of v1.1.37.02: the lines that continue a line
    /// are joined to it before the escapes are read -- the line above it is
    /// trimmed, and the line that continues it is trimmed too --, so the
    /// escape that ends the line above carries the first character of the line
    /// that comes. The blank lines and the lines that carry only a comment
    /// between the two are not a part of it, and they carry no token.
    pub(super) fn the_escape_of_the_line_above_carries_the_line(&self, index: usize, escape: char) -> bool {
        let Some(token) = self.tokens.get(index) else {
            return false;
        };
        // The token has to be the first one of its line, and nothing but
        // whitespace may come before it on that line.
        if index > 0 && self.tokens[index - 1].kind != TokenKind::Newline {
            return false;
        }
        let Some(line) = self.lines.get(token.line as usize - 1) else {
            return false;
        };
        let before: String = line
            .chars()
            .take(token.column.saturating_sub(1) as usize)
            .collect();
        if !before.trim().is_empty() {
            return false;
        }
        // The line above is the line of the last token that is not a newline:
        // the lines of a section that was merged into it carry no token.
        let Some(above) = (0..index)
            .rev()
            .map(|at| &self.tokens[at])
            .find(|other| other.kind != TokenKind::Newline)
        else {
            return false;
        };
        if above.line >= token.line {
            return false;
        }
        let Some(text) = self.lines.get(above.line as usize - 1) else {
            return false;
        };
        text.trim_end_matches([' ', '\t', '\r']).ends_with(escape)
    }

    /// The place where the parameter that starts here ends.
    ///
    /// The end of the parameter is the comma that separates it from the
    /// next one, or the end of the statement. The line that comes begins
    /// with an operator continues the parameter that is being read.
    pub(super) fn the_end_of_a_parameter(&self, start: usize) -> usize {
        let mut index = start;
        let mut depth = 0usize;
        let delimiter = self
            .tokens
            .get(start)
            .map(|token| self.the_delimiter_of(token.line))
            .unwrap_or(",")
            .to_string();
        while index < self.tokens.len() {
            let token = &self.tokens[index];
            match token.kind {
                TokenKind::Newline => {
                    // The line continues when the line that comes begins with
                    // an operator, and the empty lines between the two are
                    // not a part of it.
                    if !self.the_line_of_a_legacy_command_continues_at(index) {
                        break;
                    }
                    index += 1;
                    while index < self.tokens.len() && self.tokens[index].kind == TokenKind::Newline
                    {
                        index += 1;
                    }
                    continue;
                }
                TokenKind::Eof => break,
                TokenKind::Op => match token.value.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth = depth.saturating_sub(1),
                    "," if depth == 0
                        && token.value == delimiter
                        // The comma that an escape carries is a literal in the
                        // text of a parameter of a command, and it does not
                        // separate the parameters.
                        && !self.the_comma_is_escaped(index) =>
                    {
                        break;
                    }
                    _ => {}
                },
                _ => {}
            }
            index += 1;
        }
        index
    }

    /// The parameters of a command of v2.
    ///
    /// Measured on the binary of v2.0.19: the parameters of
    /// a command are the expressions that the commas separate, up to the
    /// end of the statement. A parenthesis that opens one of them is a
    /// parameter of its own, and the value of it is the last of the list
    /// that it holds.
    pub(super) fn the_parameters_of_a_command(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let mut arguments = Vec::new();
        if !self.at_end_of_statement() {
            loop {
                if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                    // Measured on the binary of v2.0.19: the
                    // parameter that is not there keeps its place, and the
                    // parameter has no value: one that has a default takes
                    // it, and one that has none is a missing parameter.
                    let line = self.peek().line;
                    self.position += 1;
                    // Measured on the binary of the v2.0.33: the line of a
                    // command that ends with a comma continues on the line
                    // that follows.
                    if self.the_command_goes_on_at_the_next_line() {
                        arguments.push(Node::Empty { line });
                        continue;
                    }
                    // The parameter that is not there and that is the last
                    // one is dropped: the commas at the end of the
                    // parameters add nothing.
                    if self.the_rest_is_commas() {
                        while self.at_op(&[","]) {
                            self.position += 1;
                        }
                        break;
                    }
                    arguments.push(Node::Empty { line });
                    continue;
                }
                // Measured on the binary of v2.0.19: a
                // brace that opens an argument of a command opens the
                // literal of an object, and not a key: `Send {Enter}` is
                // refused with "Missing \"propertyname:\" in object
                // literal.". The key of the v2 is a text: `Send
                // "{Enter}"`.
                arguments.push(self.parse_expression().map_err(the_message_of_a_command)?);
                if self.peek().kind == TokenKind::Newline
                    && self.the_next_line_begins_with_a_comma()
                    && !self.the_next_line_carries_a_hotkey()
                {
                    self.skip_newlines();
                }
                if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                    self.position += 1;
                    // Measured on the binary of the v2.0.33: the line of a
                    // command that ends with a comma continues on the line
                    // that follows, and the argument that comes there is the
                    // next one: the `MsgBox "a",` of one line and the
                    // `"b",` of the next are one call with two arguments.
                    if self.the_command_goes_on_at_the_next_line() {
                        continue;
                    }
                    // Measured on the binary of v2.0.19: the
                    // commas at the end of the parameters of a command add
                    // nothing: `One "a",` calls `One` with one parameter.
                    if self.the_rest_is_commas() {
                        while self.at_op(&[","]) {
                            self.position += 1;
                        }
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        Ok(arguments)
    }

    /// Whether the command goes on at the line that follows, and the place
    /// it goes to when it does.
    ///
    /// Measured on the binary of the v2.0.33: the command of the v2 is a
    /// call whose parentheses are not written, and the line that ends with a
    /// comma continues on the line that follows. The empty lines and the
    /// comments between the two are not a part of it.
    ///
    /// The end of the script is the end of the command: the comma at the end
    /// of the last line adds nothing. The brace that closes a block does
    /// not end the command: the `MsgBox "a",` of a line whose next line is
    /// the `}` of the block is an "Unexpected "}"" and not a call.
    ///
    /// The v1 is the other way: the command of the v1 is a command, and the
    /// comma at the end of its line does not open the line that follows.
    pub(super) fn the_command_goes_on_at_the_next_line(&mut self) -> bool {
        if !self
            .dialect
            .the_line_of_a_command_that_ends_with_a_comma_continues()
        {
            return false;
        }
        if self.peek().kind != TokenKind::Newline {
            return false;
        }
        // The line continues when the token that ends it is one of the
        // operators that hold the line open, and the comma is one of them.
        if !self.the_line_continues() {
            return false;
        }
        // The hotkey that comes next is a hotkey, and not an argument of the
        // command.
        if self.the_next_line_carries_a_hotkey() {
            return false;
        }
        let at = self.position;
        self.skip_newlines();
        if self.peek().kind == TokenKind::Eof {
            // The end of the script is the end of the command, and the comma
            // that ends the line is dropped.
            self.position = at;
            return false;
        }
        true
    }

    /// Whether the rest of the statement holds nothing but commas.
    ///
    /// Measured on the binary of v2.0.19: the commas at the
    /// end of the parameters of a command add nothing: `One "a",` calls
    /// `One` with one parameter.
    pub(super) fn the_rest_is_commas(&self) -> bool {
        let mut index = self.position;
        while index < self.tokens.len() {
            let token = &self.tokens[index];
            match token.kind {
                // Measured on the binary of v2.0.19: the line
                // that ends with a comma continues on the next one, and the
                // empty lines between the two are not a part of it.
                TokenKind::Newline => {
                    if !self.the_line_continues_at(index) {
                        return true;
                    }
                    index += 1;
                    while index < self.tokens.len() && self.tokens[index].kind == TokenKind::Newline
                    {
                        index += 1;
                    }
                    // The value that comes after the newlines is a part of
                    // the statement, and the walk looks at it.
                    continue;
                }
                TokenKind::Eof => return true,
                TokenKind::Op if token.value == "}" => return true,
                TokenKind::Op if token.value == "," => {}
                _ => return false,
            }
            index += 1;
        }
        true
    }

    pub(super) fn parse_assignment(&mut self, name_token: Token) -> Result<Vec<Node>, SyntaxError> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // name of the v1 may not carry an illegal character, and the target
        // of an assignment is a variable: the `a"b" := 5` is refused.
        if let Some(refusal) = self.the_refusal_of_the_name(&name_token) {
            return Err(refusal);
        }
        let operator = self.peek().clone();
        // Measured on the binary of v1.1.37.02: the equal sign
        // assigns in the v1, and the table of the dialect says which operators
        // write a value.
        let op = if operator.value == "=" && self.dialect.policy().parser.assign_with_equal {
            AssignOp::Set
        } else {
            match the_assignment_operator(&operator.value) {
                Some(op) => op,
                None => {
                    return Err(SyntaxError {
                        message: format!(
                            "expected an assignment operator after {:?}",
                            name_token.value
                        ),
                        line: operator.line,
                        column: operator.column,
                    });
                }
            }
        };
        // Measured on the binary of v2.0.19: the name of a
        // built-in variable that the dialect does not let a script write may
        // not be the output variable of an assignment, and the refusal is at
        // the load: it is the one of every scope, and a local variable may
        // not carry the name either.
        let output_var_err = if self.dialect.is_the_v1() {
            self.the_output_variable_is_refused(&name_token, op)
        } else {
            if let Some(error) = self.the_output_variable_is_refused(&name_token, op) {
                return Err(error);
            }
            None
        };
        self.next();
        if self.dialect.is_the_v1()
            && self.peek().kind == TokenKind::Newline
            && self.the_next_line_is_a_continuation_line_of_the_v1(self.position)
        {
            self.skip_newlines();
        }
        let value = match self.the_empty_value_of_an_assignment() {
            Some(value) => value,
            None => {
                // Measured on the binary of v1.1.37.02: the assignment whose
                // right side opens with another assignment operator has no
                // target: the `x := := 5` evaluates the five, writes it
                // nowhere, and leaves x empty.
                if self.dialect.policy().parser.assign_with_equal
                    && (self.at_an_assignment_operator() || self.at_op(&["="]))
                {
                    let line = self.peek().line;
                    self.parse_the_assignment(
                        Node::Var {
                            name: String::new(),
                            line,
                        },
                        false,
                    )?
                } else {
                    self.the_expression_of_a_statement()?
                }
            }
        };
        self.the_unset_operand_of_a_compound_assignment(op, &value, &operator)?;
        // Measured on the binary of v2.0.19: the expression
        // ends at the comma, and the rest of the line is the list of v1.
        let legacy = self.the_legacy_list()?;
        if legacy.is_empty()
            && let Some(error) = output_var_err
        {
            return Err(error);
        }
        self.end_of_statement()?;
        self.the_assignment_is_recorded(
            &name_token.value,
            op,
            name_token.line,
            name_token.column,
            true,
        );
        let mut statements = vec![Node::Assign {
            name: name_token.value,
            op,
            value: Box::new(value),
            line: name_token.line,
        }];
        statements.extend(legacy);
        Ok(statements)
    }

    /// The refusal of a name that the dialect does not let a script write.
    ///
    /// Measured on the binary of v2.0.19: the name of a
    /// built-in variable that the dialect does not let a script write may
    /// not be the output variable of an assignment, and the refusal is at
    /// the load. The compound operator has its own reason: it says that
    /// the variable cannot be assigned a value.
    ///
    /// Measured on the binary of v1.1.37.02: the reason of
    /// the v1 is the same for every operator, and the concat is the one
    /// that the v1 accepts.
    pub(super) fn the_output_variable_is_refused(&self, token: &Token, op: AssignOp) -> Option<SyntaxError> {
        // Measured on the binary of v2.0.33: `IsSet` is an intrinsic operator
        // in v2 that requires `(` immediately after it, so assigning to it or
        // using it as a `for` output variable is refused with `Missing "("`.
        if !self.dialect.is_the_v1() && token.value.eq_ignore_ascii_case("isset") {
            return Some(SyntaxError {
                message: format!("Missing \"(\"\n     Specifically: {}", token.value),
                line: token.line,
                column: token.column,
            });
        }
        let message = self
            .dialect
            .the_refusal_of_the_write_of_a_built_in_variable(&token.value, op)?;
        Some(SyntaxError {
            message,
            line: token.line,
            column: token.column,
        })
    }

    /// The refusal of the dialect to the increment of a value.
    ///
    /// The value is the one of the statement, and the refusal is the one of
    /// the line that is the increment alone: the increment that is inside an
    /// expression, or the one that has something after it, is not refused.
    ///
    /// The name of the value is the one that the script spelled, and the
    /// reason is the one of the dialect.
    pub(super) fn the_refusal_of_the_increment(&self, node: &Node) -> Option<String> {
        let Node::Unary {
            op: UnaryOp::PostIncrement | UnaryOp::PostDecrement,
            operand,
            ..
        } = node
        else {
            return None;
        };
        let Node::Var { name, .. } = operand.as_ref() else {
            return None;
        };
        self.dialect
            .the_refusal_of_the_increment_of_a_built_in_variable(name)
    }

    /// The refusal of a name that carries a quote in the tail of a list.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the tail of a list as symbols, and the name of each one of them
    /// is checked: the `x := 1, a"b"` is refused with the name of it, and so
    /// is the `x := 1, "a"b"` with the name "b"".
    ///
    /// The name of a function is not the name of a variable, and the v1 does
    /// not refuse it: the `x := 1, a"b"(2)` is refused with "Call to
    /// nonexistent function.", and the call is checked at the end of the load.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the backslash is
    /// not a letter of a name in an expression, and the items of the tail are
    /// expressions: the `x := 1, A\B` is refused with the symbol that begins
    /// at the backslash, and so is the `x := 1, f\g(2)`.
    pub(super) fn the_refusal_of_a_name_of_the_tail(&self, start: usize) -> Option<SyntaxError> {
        let end = the_end_of_the_line_of(self, start);
        for index in start..end {
            let token = &self.tokens[index];
            if token.kind != TokenKind::Name {
                continue;
            }
            if let Some(refusal) = self.the_refusal_of_the_backslash(token) {
                return Some(refusal);
            }
            let is_a_call = self
                .tokens
                .get(index + 1)
                .map(|next| next.value == "(" && !next.spaced)
                .unwrap_or(false);
            if is_a_call {
                continue;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
            // the name that carries a percent sign is a text and not the name
            // of a variable: the `x := 1, a`%b` is a script that loads.
            if the_name_carries_a_percent_sign(&token.value) {
                continue;
            }
            if let Some(refusal) = self.the_refusal_of_the_name(token) {
                return Some(refusal);
            }
        }
        None
    }

    /// The item of a list that may be an assignment: an item that comes after
    /// the first one, in a dialect whose lists carry them.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, the conversion of the infix array): after a comma that
    /// separates statements, a `VAR =` becomes a `VAR :=`, and the scan
    /// cascades to the right while the pattern repeats -- `b = c = 1` writes
    /// both. The first item of a list is never converted, and the left side
    /// has to be a variable that the script may write: `A_ScriptDir = 2`
    /// stays a comparison and is not refused, a property and an index are not
    /// a variable, and the comma that separates the parameters of a function
    /// is not one of these commas.
    pub(super) fn the_item_that_may_be_an_assignment(&mut self) -> Result<Node, SyntaxError> {
        if !self.dialect.the_items_after_the_first_may_assign() {
            return self.parse_expression();
        }
        let Some(name) = self.tokens.get(self.position) else {
            return self.parse_expression();
        };
        let Some(equal) = self.tokens.get(self.position + 1) else {
            return self.parse_expression();
        };
        if name.kind != TokenKind::Name
            || equal.kind != TokenKind::Op
            || equal.value != "="
            // Measured on the binary of v1.1.37.02: the name that carries a
            // percent sign is a text and not the name of a variable.
            || the_name_carries_a_percent_sign(&name.value)
            || self
                .dialect
                .the_refusal_of_the_write_of_a_built_in_variable(&name.value, AssignOp::Set)
                .is_some()
        {
            return self.parse_expression();
        }
        let (name, line) = (name.value.clone(), name.line);
        self.position += 2;
        // The scan cascades to the right: the value of the assignment may be
        // an assignment of its own.
        let value = self.the_item_that_may_be_an_assignment()?;
        Ok(Node::Assign {
            name,
            op: AssignOp::Set,
            value: Box::new(value),
            line,
        })
    }

    /// The list of v1 that may follow the expression of a statement.
    ///
    /// Measured on the binary of v2.0.19: the expression of
    /// a statement ends at the comma, and the rest of the line is the list
    /// of v1: it is evaluated, and its value is thrown away. The value
    /// that is not there in the list is a "Syntax error.", and the comma
    /// that follows it is named.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// reads the tail of a statement as a list of items, and an item that is
    /// not an expression is a text: it is the parameter of a command, and the
    /// v1 does not run it and does not refuse it. The `f(1) FileAppend,
    /// [tail], *` runs nothing and the load does not fail, and the items that
    /// come after the text do not run either.
    pub(super) fn the_legacy_list(&mut self) -> Result<Vec<Node>, SyntaxError> {
        if !self.at_op(&[","]) {
            // Measured on the binary of v2.0.19: a line that
            // begins with a comma continues the statement of the line before it
            // -- `x := 1` and then `, ++x` is one line of two statements --
            // and a line that begins with a comma at the start of the script is
            // refused, because there is no line before it to continue.
            if (!self.dialect.policy().parser.a_comma_separates_statements && !self.dialect.is_the_v1())
                || !self.the_next_line_begins_with_a_comma()
            {
                return Ok(Vec::new());
            }
            self.skip_newlines();
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the v1
        // reads the tail of a list as symbols, and the name of each one of
        // them is checked: the `x := 1, a"b"` is refused with the name of it,
        // and so is the `x := 1, "a"b"` with the name "b"".
        if self.dialect.the_names_of_a_tail_are_checked()
            && let Some(refusal) = self.the_refusal_of_a_name_of_the_tail(self.position) {
                return Err(refusal);
            }
        self.position += 1;
        // The items of the list are read here, and the assignment of an
        // item of it is not the output variable of the statement.
        self.in_the_legacy_list = true;
        self.in_the_items_of_the_list_of_the_v1 = true;
        let mut items = Vec::new();
        loop {
            if self.at_end_of_statement() {
                // Measured on the binary of v2.0.19: the line
                // that ends with a comma continues on the next one, and the
                // empty lines between the two are not a part of it.
                //
                // Measured on the binary of v2.0.19: the line
                // that begins with a comma continues the statement of the line
                // before it, and the comma is the first thing of it.
                if self.peek().kind == TokenKind::Newline {
                    let continues = self.the_line_continues()
                        || ((self.dialect.policy().parser.a_comma_separates_statements
                            || self.dialect.is_the_v1())
                            && self.the_next_line_begins_with_a_comma());
                    if !continues {
                        break;
                    }
                    self.skip_newlines();
                    if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                        self.position += 1;
                    }
                } else {
                    break;
                }
            }
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                if self.dialect.the_tail_of_a_list_is_text() {
                    // The item is a text: the v1 does not run it, and the load
                    // does not fail.
                    self.position = the_end_of_the_line_of(self, self.position);
                    break;
                }
                return Err(self.error(format!(
                    "Syntax error.\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, self.position)
                )));
            }
            // The item of the list is an expression, and the v1 reads it as
            // one: the name of a command is a variable when it is read as an
            // expression, and the variable has no value. An item that comes
            // after the first may be an assignment in a dialect whose lists
            // carry them.
            let item = match self.the_item_that_may_be_an_assignment() {
                Ok(item) => item,
                Err(error) => {
                    if !self.dialect.the_tail_of_a_list_is_text() {
                        return Err(error);
                    }
                    // The item is not an expression: the v1 reads it as a
                    // text, and the text is not run and does not fail.
                    self.position = the_end_of_the_line_of(self, self.position);
                    break;
                }
            };
            items.push(item);
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                self.position += 1;
                continue;
            }
            // The list continues on the next line when that line begins with a
            // comma, and the loop sees it at its head.
            continue;
        }
        // The text that is left after the last item is not read: the v1 does
        // not run it, and it does not fail.
        self.in_the_items_of_the_list_of_the_v1 = false;
        if self.dialect.the_tail_of_a_list_is_text() && !self.at_end_of_statement() {
            self.position = the_end_of_the_line_of(self, self.position);
        }
        if items.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![Node::Legacy {
            items,
            line: self.peek().line,
        }])
    }

    /// The equal sign of v1 is not the equal sign of v2.
    ///
    /// The assignment of v2 is `:=`, and v2 says so when the script writes
    /// the equal sign of v1.
    pub(super) fn the_equal_sign_is_not_an_assignment(&self, line: u32) -> SyntaxError {
        let start = self.position - 1;
        let mut end = start;
        while end < self.tokens.len() && self.tokens[end].kind != TokenKind::Newline {
            end += 1;
        }
        SyntaxError {
            message: format!(
                "Syntax error. Did you mean to use \":=\"?\n     Specifically: {}",
                the_source_of_the_tokens(self, start, end)
            ),
            line,
            column: self
                .tokens
                .get(start)
                .map(|token| token.column)
                .unwrap_or(1),
        }
    }

    /// Measured on the binary of v2.0.33: `x = 1` is the v1 assignment and
    /// the v2 refuses it, but `x = 1 ? a : b` is an expression: the question
    /// makes the line one, and the equal sign there is the comparison.
    pub(super) fn the_question_is_in_the_rest_of_the_line(&self) -> bool {
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind != TokenKind::Newline {
            if self.tokens[at].kind == TokenKind::Op && self.tokens[at].value == "?" {
                return true;
            }
            at += 1;
        }
        false
    }

    /// Read the line that begins with a name and an equal sign as an
    /// expression, from the name at `start`.
    pub(super) fn the_equal_with_a_question_is_an_expression(
        &mut self,
        start: usize,
        line: u32,
    ) -> Result<Vec<Node>, SyntaxError> {
        self.position = start;
        let value = self.the_expression_of_a_statement()?;
        let legacy = self.the_legacy_list()?;
        self.end_of_statement()?;
        let mut statements = vec![Node::Expression {
            value: Box::new(value),
            line,
        }];
        statements.extend(legacy);
        Ok(statements)
    }

    /// Whether the parenthesis that is open is the list of the parameters
    /// of an arrow function.
    ///
    /// The arrow function of v2 is `(a, b) => a + b`, and the parenthesis
    /// of an expression is `(a + b)`. The token that follows the closing
    /// parenthesis says which one it is.
    pub(super) fn at_the_parameters_of_an_arrow_function(&self) -> bool {
        self.at_the_arrow_params(self.position, 0)
    }

    pub(super) fn at_the_parameters_of_an_arrow_function_at(&self, open: usize) -> bool {
        self.tokens
            .get(open)
            .is_some_and(|token| token.kind == TokenKind::Op && token.value == "(")
            && self.at_the_arrow_params(open + 1, 0)
    }

    pub(super) fn at_the_arrow_params(&self, start: usize, mut depth: usize) -> bool {
        let mut index = start;
        while index < self.tokens.len() {
            let token = &self.tokens[index];
            if token.kind == TokenKind::Op {
                match token.value.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        if depth == 0 {
                            // The parenthesis that is open ends here.
                            let mut after = index + 1;
                            while self
                                .tokens
                                .get(after)
                                .is_some_and(|next| next.kind == TokenKind::Newline)
                            {
                                after += 1;
                            }
                            return self
                                .tokens
                                .get(after)
                                .is_some_and(|next| next.kind == TokenKind::Op && next.value == "=>");
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
            }
            index += 1;
        }
        false
    }

    /// The arguments of a call, between the parentheses.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// parenthesis that closes the list of the arguments and the comma that
    /// separates them end the value that is being read: the `StrLen(1 +)` is
    /// the operand that is not there, and so is the `SubStr("abc", 1 +, 1)`.
    pub(super) fn parse_arguments(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let outer_bracket = self.expected_bracket;
        let outer_comma = self.the_comma_ends_the_value;
        let outer_header = self.in_block_header;
        self.expected_bracket = Some(")");
        self.the_comma_ends_the_value = true;
        self.in_block_header = false;
        let arguments = self.the_arguments_between_the_parentheses();
        self.expected_bracket = outer_bracket;
        self.the_comma_ends_the_value = outer_comma;
        self.in_block_header = outer_header;
        arguments
    }

    /// The arguments that are between the parentheses.
    pub(super) fn the_arguments_between_the_parentheses(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let mut arguments = Vec::new();
        // The parenthesis that opens the list of the arguments: the line of
        // the refusal of the list that is not closed is its line.
        let open_line = self.tokens[self.position.saturating_sub(1)].line;
        if self.at_op(&[")"]) {
            return Ok(arguments);
        }
        loop {
            // The bracket that the end of the line does not close.
            if let Some(refusal) = self.the_refusal_of_the_bracket_that_the_line_does_not_close() {
                return Err(refusal);
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: the argument
            // that is not there and that comes after a newline keeps its
            // place -- the `f(1,` of one line and the `, 2)` of the next are
            // the `f(1,, 2)`, which is refused with "Blank parameter". The
            // line that follows is a part of the list only when it is a
            // continuation line of the v1: the `f(1,` and the `2)` are two
            // lines, and the second one holds no action.
            if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
                self.skip_newlines();
            }
            if arguments.is_empty() && self.at_op(&[")"]) {
                return Ok(arguments);
            }
            // Measured on the binary of v2.0.19: the
            // parameter that is not there keeps its place, and it has no
            // value.
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                let line = self.peek().line;
                self.position += 1;
                // The parameter that is not there and that is the last one
                // is dropped: the commas at the end of the list add
                // nothing.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 counts it: the `f(,)` is refused with
                // "Blank parameter" when f takes one parameter, and the v2
                // drops it.
                if self.the_hole_is_the_last_one(")") {
                    if self.dialect.the_comma_at_the_end_of_a_list_is_a_parameter() {
                        arguments.push(Node::Empty { line });
                    }
                    // The commas that are left are the end of the list: the
                    // position goes to the bracket that closes it, and the
                    // list of the arguments ends with it.
                    //
                    // Measured on the binary of the v2.0.33: the
                    // `f("A",,,)` is one call with one argument, and the
                    // tree refused it with "Missing ")"".
                    let mut at = self.position;
                    while at < self.tokens.len() {
                        let token = &self.tokens[at];
                        let is_the_end_of_the_list = token.kind == TokenKind::Newline
                            || (token.kind == TokenKind::Op && token.value == ",");
                        if !is_the_end_of_the_list {
                            break;
                        }
                        at += 1;
                    }
                    self.position = at;
                    break;
                }
                arguments.push(Node::Empty { line });
                // The list may be written in more than one line.
                self.skip_the_newlines_of_a_list()?;
                continue;
            }
            // The bracket that is not closed is the failure, and not the
            // operand that is not there inside it.
            //
            // The star that ends an argument is the spread of it, and not a
            // multiplication: the parser is told to stop there, and the
            // argument that it read is the value that is spread.
            let outer_spread = self.the_star_spreads_the_argument;
            self.the_star_spreads_the_argument = true;
            let parsed = self.parse_expression();
            self.the_star_spreads_the_argument = outer_spread;
            let mut argument = match parsed {
                Ok(argument) => argument,
                Err(error) => return Err(self.the_error_of_the_bracket(error, ")", open_line)),
            };
            if self.at_op(&["*"]) {
                let at = self.position;
                // The token after the star is the one that says whether the
                // star spreads the argument: a comma or the parenthesis that
                // closes the list says that it does, and the test is made
                // before the star is taken.
                let after = self.the_token_after_the_newlines();
                let after_ends_the_argument = matches!(
                    after,
                    Some(token)
                        if token.kind == TokenKind::Op
                            && (token.value == ")" || token.value == ",")
                );
                let after_is_a_comma = after
                    .map(|token| token.kind == TokenKind::Op && token.value == ",")
                    .unwrap_or(false);
                let star = self.next();
                // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: a
                // mark `?` that follows the star is refused at the load, and
                // the v2.0.33 names the mark.
                if let Some(refusal) = self.the_refusal_of_the_mark_that_follows_the_star() {
                    return Err(refusal);
                }
                // Measured on the binary of v2.0.19: only the
                // last argument of a call may carry the star. A comma after
                // it -- the middle spread and the comma at the end of the
                // list -- is refused with "Missing operand.", and the text
                // that is named begins at the star. The refusal is not the
                // one of the bracket that is missing, so it keeps its own
                // wording inside the list of another call.
                let ends_the_argument = after_ends_the_argument;
                if !ends_the_argument || after_is_a_comma {
                    return Err(SyntaxError {
                        message: format!(
                            "Missing operand.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, at)
                        ),
                        line: star.line,
                        column: star.column,
                    });
                }
                argument = Node::Spread {
                    value: Box::new(argument),
                    line: star.line,
                };
            }
            arguments.push(argument);
            // The list may be written in more than one line.
            self.skip_the_newlines_of_a_list()?;
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                let line = self.peek().line;
                self.position += 1;
                // A comma at the end of the list is allowed, and the list may
                // be written in more than one line: the comma may be
                // followed by the newlines of the bracket that closes it.
                // Measured on the binary of the v2.0.33: the `f(` of one
                // line, the `2, "x",` of the next and the `)` of the third
                // is one call with two arguments, and the tree refused it
                // with "Unexpected ")"".
                if let Some(at) = self.the_bracket_that_closes_the_list_is_there(")") {
                    self.position = at;
                    // Measured on the binary of AutoHotkey v1.1.37.02 the v1 counts the comma at the end of the
                    // list: the `f(1,)` is refused with "Too many parameters
                    // passed to function." when f takes one parameter, and the
                    // v2 accepts it.
                    if self.dialect.the_comma_at_the_end_of_a_list_is_a_parameter() {
                        arguments.push(Node::Empty { line });
                    }
                    break;
                }
                continue;
            }
            break;
        }
        // The arguments may be written in more than one line.
        self.skip_the_newlines_of_a_list()?;
        Ok(arguments)
    }

    /// Whether the `*` that is there ends the argument of a call.
    ///
    /// Measured on the binary of v2.0.19: a star that is
    /// followed by a comma or by the parenthesis that closes the list is the
    /// spread of the argument; a star that is followed by a value is a
    /// multiplication.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: a star that
    /// a mark `?` follows is refused by both, and the refusal names the star
    /// or the mark -- so the expression stops at the star and leaves it to the
    /// list of the arguments, which is the one that refuses it.
    pub(super) fn the_star_ends_this_argument(&self) -> bool {
        if self.dialect.is_the_v1() {
            return matches!(
                self.the_token_after_the_newlines(),
                Some(token)
                    if token.kind == TokenKind::Op && (token.value == ")" || token.value == "]")
            );
        }
        matches!(
            self.the_token_after_the_newlines(),
            Some(token)
                if token.kind == TokenKind::Op
                    && (token.value == ")"
                        || token.value == ","
                        || token.value == "]"
                        || token.value == "?")
        )
    }

    /// The refusal of the mark `?` that follows the star of a spread.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the mark that
    /// follows the star of a spread is refused at the load by both of them.
    /// The v2.0.33 reads it as the mark of the spread -- a spread is not the
    /// name of a variable, so the mark is refused with "Syntax error." and the
    /// text from the `?` -- and the v2.1-alpha.39 refuses the star that does
    /// not end the argument with "Missing operand." and the text from the
    /// star, which is the refusal the list gives already.
    ///
    /// The position is the one after the star, which is where the mark is
    /// looked for.
    pub(super) fn the_refusal_of_the_mark_that_follows_the_star(&self) -> Option<SyntaxError> {
        if self.dialect.policy().parser.the_chain_may_be_skipped {
            return None;
        }
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            at += 1;
        }
        let mark = self.tokens.get(at)?;
        if mark.kind != TokenKind::Op || mark.value != "?" {
            return None;
        }
        let a_bracket_follows = matches!(
            self.tokens.get(at + 1),
            Some(after)
                if after.kind == TokenKind::Op
                    && matches!(after.value.as_str(), ")" | "]" | "," | ":")
        );
        if !a_bracket_follows {
            return None;
        }
        Some(SyntaxError {
            message: format!(
                "Syntax error.\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, at)
            ),
            line: mark.line,
            column: mark.column,
        })
    }

    /// The token that comes after the newlines that are there.
    pub(super) fn the_token_after_the_newlines(&self) -> Option<&Token> {
        let mut at = self.position + 1;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        self.tokens.get(at)
    }

    /// Whether the bracket that closes the list is there, past the newlines
    /// that may be between it and the comma that ends the list.
    ///
    /// Measured on the binary of the v2.0.33: the list may be written in more
    /// than one line, and the comma that ends it may be followed by the
    /// newlines of the bracket that closes it: the `f(` of one line, the
    /// `2, "x",` of the next and the `)` of the third is one call with two
    /// arguments.
    pub(super) fn the_bracket_that_closes_the_list_is_there(&self, bracket: &str) -> Option<usize> {
        if !self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
            return None;
        }
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        self.tokens
            .get(at)
            .filter(|token| token.kind == TokenKind::Op && token.value == bracket)
            .map(|_| at)
    }

    /// Whether the parameter that is not there is the last one of the list.
    ///
    /// Measured on the binary of v2.0.19: the commas at the
    /// end of the list add nothing, and the parameter that is not there and
    /// that is the last one is dropped with them. The list may be written in
    /// more than one line.
    pub(super) fn the_hole_is_the_last_one(&self, bracket: &str) -> bool {
        if !self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
            return false;
        }
        let mut index = self.position;
        while index < self.tokens.len() && self.tokens[index].kind == TokenKind::Newline {
            index += 1;
        }
        while index < self.tokens.len() {
            let token = &self.tokens[index];
            match token.kind {
                TokenKind::Newline if self.the_newlines_inside_a_bracket_may_be_skipped(index) => {
                    index += 1
                }
                TokenKind::Op if token.value == "," => index += 1,
                TokenKind::Op if token.value == bracket => return true,
                _ => return false,
            }
        }
        true
    }

    /// Whether the newlines that are there may be skipped, because the name
    /// of the parameter that comes after them is there.
    ///
    /// Measured on the binary of the v2.0.33: the list of the parameters may
    /// be written in more than one line: the `F(a,` of one line and the
    /// `b := 0)` of the next is one declaration with two parameters, and the
    /// tree refused it with "Missing parameter name.".
    pub(super) fn skip_the_newlines_of_a_parameter(&mut self) {
        if !self
            .dialect
            .the_list_of_the_parameters_may_be_written_in_more_than_one_line()
        {
            if self.dialect.is_the_v1() && self.the_next_line_begins_with_a_comma() {
                self.skip_newlines();
            }
            return;
        }
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        if self.tokens.get(at).is_some_and(|token| {
            token.kind == TokenKind::Name
                || token.kind == TokenKind::Keyword
                || (token.kind == TokenKind::Op
                    && matches!(token.value.as_str(), "&" | "*" | "," | ")" | "]"))
        }) {
            self.position = at;
        }
    }

    /// The parameters of a function, between the parentheses.
    ///
    /// A parameter is a name. It may carry a default -- `Name(a, b := 1)`
    /// -- and it may be the one that takes the rest of the arguments --
    /// `Name(a, rest*)`.
    ///
    /// The parameter by reference is not carried: the reference operator is
    /// not, and a parameter written that way says so.
    pub(super) fn parse_parameters(&mut self) -> Result<Vec<Parameter>, SyntaxError> {
        let mut parameters = Vec::new();
        self.skip_the_newlines_of_a_parameter();
        if self.at_op(&[")"]) {
            return Ok(parameters);
        }
        loop {
            // The list of the parameters may be written in more than one line.
            self.skip_the_newlines_of_a_parameter();
            let mut name_token = self.next();
            // The ByRef marker of v2: `&x` says that the caller must
            // pass a reference, and that the parameter is an alias of
            // the variable of the caller.
            let mut by_ref = false;
            if name_token.kind == TokenKind::Op && name_token.value == "&" {
                by_ref = true;
                name_token = self.next();
            }
            // The ByRef word of the v1: `f(ByRef x)` makes the parameter an
            // alias of the variable the caller gives.
            if self.dialect.the_byref_is_a_word_of_the_parameters()
                && name_token.kind == TokenKind::Name
                && name_token.value.eq_ignore_ascii_case("byref")
            {
                by_ref = true;
                name_token = self.next();
            }
            // Measured on the binary of v2.0.19: the rest of
            // the arguments may be a parameter without a name: `f(*)` is a
            // function of v2, and the arguments that it takes go nowhere.
            let mut variadic = false;
            // The line and the column of the name: the refusal of it names
            // the place where the name is.
            let line = name_token.line;
            let column = name_token.column;
            let name = if name_token.kind == TokenKind::Op && name_token.value == "*" {
                variadic = true;
                String::new()
            } else {
                // Measured on the binary of v2.0.19: a parameter
                // may be named after a function of the machine and after a
                // class of the dialect -- `f(exitapp)` and `f(class)` are
                // both of them -- and the word that the language reserves
                // says that it may not be the name of a variable.
                let is_a_name = name_token.kind == TokenKind::Name
                    || (name_token.kind == TokenKind::Keyword
                        && (self.dialect.is_the_v1()
                            || matches!(
                                crate::lexer::the_refusal_of_a_word(&name_token.value),
                                Some(TheRefusal::Func) | Some(TheRefusal::Class)
                            )))
                    // Measured on the binary of AutoHotkey v1.1.37.02 the names of the v1 may begin with a
                    // number, and the name of a parameter is one of them: the
                    // `f(1) {` is a definition, and the parameter of it is
                    // the variable "1".
                    || (name_token.kind == TokenKind::Number
                        && self.dialect.the_numbers_may_be_names());
                if !is_a_name {
                    // A name that begins with a number is refused by the
                    // lexer, a reserved word is a word that cannot be a
                    // name, and everything else is a name that is missing.
                    let message = match name_token.kind {
                        TokenKind::Number => format!(
                            "This variable name starts with a number, which is not allowed:\n{:?}",
                            the_name_that_begins_with_a_number(&name_token)
                        ),
                        TokenKind::Keyword => format!(
                            "The following reserved word must not be used as a variable name:\n{:?}",
                            name_token.value
                        ),
                        _ => format!(
                            "Missing parameter name.\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        ),
                    };
                    return Err(SyntaxError {
                        message,
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                if !self.dialect.is_the_v1() && name_token.value.eq_ignore_ascii_case("isset") {
                    return Err(SyntaxError {
                        message: format!(
                            "The following reserved word must not be used as a variable name:\n{:?}",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                name_token.value
            };
            // Measured on the binary of v2.0.19: a parameter
            // may not carry the name of a built-in variable, and the
            // declaration says that it conflicts with it. The name is
            // named as the script spelled it.
            if crate::variables::is_built_in(&name) {
                return Err(SyntaxError {
                    message: format!(
                        "This parameter declaration conflicts with an existing built-in variable.\n     Specifically: {name}"
                    ),
                    line,
                    column,
                });
            }
            if !variadic && self.at_op(&["*"]) {
                self.position += 1;
                variadic = true;
            }
            // Measured on the binary of v2.0.19: the question mark
            // after the name marks the parameter optional -- `f(a, b?)` --
            // and a call that leaves it out leaves the variable of it unset.
            // The optional one may not carry a default: `f(a, b? := 2)` is
            // refused with "Missing comma".
            let mut optional = false;
            if self.at_op(&["?"]) {
                self.position += 1;
                optional = true;
                if self.at_op(&[":="])
                    || (self
                        .dialect
                        .the_default_of_a_parameter_may_be_written_with_the_equal_sign()
                        && self.at_op(&["="]))
                {
                    return Err(SyntaxError {
                        message: format!(
                            "Missing comma\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
            }
            let mut default = None;
            // Measured on the binary of v1.1.37.02: the v1
            // writes the default value of a parameter with the equal sign as
            // well: `f(a = 5)` and `f(a := 5)` are the same.
            if self.at_op(&[":="])
                || (self
                    .dialect
                    .the_default_of_a_parameter_may_be_written_with_the_equal_sign()
                    && self.at_op(&["="]))
            {
                self.position += 1;
                default = Some(Box::new(self.parse_expression()?));
            }
            // Measured on the binary of v2.0.19: a required
            // parameter may not come after an optional one -- `f(a?, b)` is
            // refused with "Parameter default required.", named after the
            // required parameter. The v1 has no optional parameter, and the
            // question mark is not a name of it: the rule is asked of the v2
            // alone.
            if !optional
                && !variadic
                && default.is_none()
                && !self.dialect.policy().parser.a_required_parameter_may_follow_an_optional_one
                && parameters
                    .iter()
                    .any(|parameter| parameter.optional || parameter.default.is_some())
            {
                return Err(SyntaxError {
                    message: format!("Parameter default required.\n     Specifically: {name}"),
                    line,
                    column,
                });
            }
            parameters.push(Parameter {
                name,
                default,
                variadic,
                by_ref,
                optional,
            });
            self.skip_the_newlines_of_a_parameter();
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                self.position += 1;
                self.skip_the_newlines_of_a_parameter();
                // Measured on the binaries of v2.0.33, of v2.1-alpha.39, of
                // v1.1.37.02 and of the v2-H: a comma that is the last thing
                // of the list of a definition is refused -- "Missing parameter
                // name." in the v2 and in the v2.1, and "Blank parameter" in
                // the v1 -- whether the list is written in one line or in more
                // than one. The comma of a call is another rule, and it is
                // read where the call is parsed.
                continue;
            }
            break;
        }
        Ok(parameters)
    }

    /// The names of the functions of the script, known before the lines of it
    /// are read.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// knows the name of a function that the script defines further down when
    /// it decides what the rest of the line is: the `f(1) { return 2 }` is
    /// refused with "Unexpected "{" when f is a function of the script, and
    /// the `MyFunc() { return 2 }` is refused with "Call to nonexistent
    /// function." when it is not.
    ///
    /// A definition of a function is a statement of its own, and the name of
    /// it is at the start of a line.
    pub(super) fn the_functions_of_the_script(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        if !self
            .dialect
            .the_tail_of_a_call_to_a_name_that_is_not_a_function_is_text()
        {
            return names;
        }
        let mut at = 0;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            // The name of a definition is at the start of a line (or immediately
            // after a closing `}` on the same line, e.g. `}Decrement(){` in v1).
            let at_the_start_of_a_line = at == 0
                || self.tokens[at - 1].kind == TokenKind::Newline
                || self.tokens[at - 1].kind == TokenKind::Eof
                || (self.tokens[at - 1].kind == TokenKind::Op && self.tokens[at - 1].value == "}");
            if at_the_start_of_a_line
                && matches!(token.kind, TokenKind::Name | TokenKind::Keyword)
                && self
                    .tokens
                    .get(at + 1)
                    .map(|next| next.kind == TokenKind::Op && next.value == "(")
                    .unwrap_or(false)
                && self.a_definition_follows_at(at + 1)
            {
                names.insert(token.value.to_lowercase());
            }
            at += 1;
        }
        names
    }

    /// Whether the name is a function of the dialect or of the script.
    ///
    /// The names of the functions of the script are known before the lines of
    /// it are read, and the name of a function that the script defines
    /// further down is one of them.
    pub(super) fn the_name_is_a_function(&self, name: &str) -> bool {
        self.the_name_is_a_builtin_function(name)
            || self.functions_of_the_script.contains(&name.to_lowercase())
    }

    /// Whether `open` (which points at `(`) is a valid parameter list closed by
    /// `)` and immediately followed (after optional newlines) by `{`, making it
    /// a v2.1 brace-body function definition expression.
    pub(super) fn a_brace_function_definition_follows_at(&self, open: usize) -> bool {
        if self
            .tokens
            .get(open)
            .is_none_or(|t| t.kind != TokenKind::Op || t.value != "(")
        {
            return false;
        }
        let mut depth = 0usize;
        let mut at = open;
        let mut expecting_param = true;
        let mut in_default = false;
        let mut saw_any = false;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            if token.kind == TokenKind::Op {
                match token.value.as_str() {
                    "(" | "[" | "{" => {
                        if depth == 1 && !in_default {
                            return false;
                        }
                        depth += 1;
                    }
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            let mut after = at + 1;
                            while self
                                .tokens
                                .get(after)
                                .is_some_and(|t| t.kind == TokenKind::Newline)
                            {
                                after += 1;
                            }
                            return self
                                .tokens
                                .get(after)
                                .is_some_and(|t| t.kind == TokenKind::Op && t.value == "{");
                        }
                    }
                    "," if depth == 1 => {
                        expecting_param = true;
                        in_default = false;
                    }
                    ":=" | "=" if depth == 1 && !expecting_param => {
                        in_default = true;
                    }
                    // Only `&` (ByRef) or `*` (variadic unnamed) may start a parameter.
                    _ if depth == 1 && expecting_param && token.value != "&" && token.value != "*" =>
                    {
                        return false;
                    }
                    // After a parameter name (before `:=`/`=`), only `?`, `*`, `:=`, `=`, `,` are valid.
                    _ if depth == 1
                        && !expecting_param
                        && !in_default
                        && !matches!(token.value.as_str(), "?" | "*") =>
                    {
                        return false;
                    }
                    _ => {}
                }
            } else if depth == 1 && expecting_param && token.kind != TokenKind::Newline {
                if token.kind != TokenKind::Name {
                    return false;
                }
                expecting_param = false;
                saw_any = true;
            }
            at += 1;
        }
        let _ = saw_any;
        false
    }

    /// Whether a definition follows the parenthesis that is at `open`.
    ///
    /// Measured on the binary of v2.0.19: the name of a
    /// function may be a word of the dialect, and the parenthesis that comes
    /// after it and a body are what make it a definition.
    pub(super) fn a_definition_follows_at(&self, open: usize) -> bool {
        let mut depth = 0usize;
        let mut at = open;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            if token.kind == TokenKind::Op {
                match token.value.as_str() {
                    "(" | "[" => depth += 1,
                    ")" | "]" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            // Measured on the binary of AutoHotkey v1.1.37.02
                            //: the v1 decides with the rest of
                            // the line, and the dialect says it.
                            if let Some(answer) = self
                                .dialect
                                .a_line_is_a_definition(&self.the_rest_of_the_line_after(at))
                            {
                                // Measured on the binary of AutoHotkey v1.1.37.02
                                //: the definition of the v1 needs
                                // a body, and the `f(a) {` at the end of the
                                // file is a call: it is refused with "Call to
                                // nonexistent function.\n     Specifically:
                                // f(a)".
                                if answer
                                    && self.dialect.the_definition_needs_a_body()
                                    && !self.the_body_of_a_definition_is_there(at)
                                {
                                    return false;
                                }
                                return answer;
                            }
                            // The fat arrow is the body of the definition, and
                            // it may be on the line of the parameters or on
                            // the one after it.
                            let mut after = at + 1;
                            while self
                                .tokens
                                .get(after)
                                .map(|token| token.kind == TokenKind::Newline)
                                .unwrap_or(false)
                            {
                                after += 1;
                            }
                            if self
                                .tokens
                                .get(after)
                                .map(|token| token.value == "=>")
                                .unwrap_or(false)
                            {
                                return true;
                            }
                            // The brace may be on a line of its own (not a `{::` hotkey).
                            return self
                                .tokens
                                .get(after)
                                .map(|token| token.value == "{")
                                .unwrap_or(false)
                                && !self
                                    .tokens
                                    .get(after + 1)
                                    .is_some_and(|t| {
                                        t.kind == TokenKind::Op && t.value == "::" && !t.spaced
                                    });
                        }
                    }
                    _ => {}
                }
            }
            if token.kind == TokenKind::Eof {
                break;
            }
            at += 1;
        }
        false
    }

    /// Whether the body of a definition is there.
    ///
    /// The body of a definition is the line that comes after the brace that
    /// opens it, and the file that ends with the brace does not have it.
    pub(super) fn the_body_of_a_definition_is_there(&self, at: usize) -> bool {
        let mut next = the_end_of_the_line_of(self, at);
        while self
            .tokens
            .get(next)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            next += 1;
        }
        self.tokens
            .get(next)
            .map(|token| token.kind != TokenKind::Eof)
            .unwrap_or(false)
    }

    /// The text of the line that comes after the token.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// decides with it whether the line is a definition of a function: the
    /// `f(a) {` is a definition and the `f(a) { return a }` is a call.
    pub(super) fn the_rest_of_the_line_after(&self, at: usize) -> String {
        let end = the_end_of_the_line_of(self, at);
        if at + 1 >= end {
            return String::new();
        }
        self.the_verbatim_source(at + 1, end)
    }

    /// The tail of the `if` of the v1: the text that follows the condition
    /// on the line of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// parses the text that follows the condition and does not run it -- the
    /// `if (1) FileDelete, marker.txt` leaves the file where it is -- and the
    /// body of the `if` is the line that comes next. The text that ends with
    /// an operator continues on the line that comes, the way an expression of
    /// the v1 continues, and the line that comes is not a statement of its
    /// own: the `if (1) FileAppend, A, *` takes the line that comes with it.
    ///
    /// The brace that opens the body of the `if` is not a part of the tail:
    /// the `if (1) {` has no tail at all, and the body of it is the block.
    pub(super) fn the_tail_of_the_if_of_the_v1(&mut self) -> Result<(bool, Vec<Node>), SyntaxError> {
        // The first line of the tail is the line of the condition, and the
        // lines that come after it are the continuation of it.
        let mut first = true;
        // Whether the tail took the line that comes with it.
        let mut took_a_line = false;
        // The places of the commas of the first line: the items of the tail
        // are the texts that come between them.
        let mut commas: Vec<usize> = Vec::new();
        // The end of the first line of the tail.
        let mut end_of_the_first_line = 0usize;
        // The place where the tail begins: the tokens that come after it are
        // the tokens of the tail.
        let start_of_the_tail = self.position;
        loop {
            let start = self.position;
            let mut depth = 0usize;
            // The place of the first parameter of the line and the place of
            // the last one: the commas that are not inside a parenthesis
            // are the ones that separate them.
            let mut first_parameter = None;
            let mut last_parameter = self.position;
            // The places of the commas of this line.
            let mut the_commas: Vec<usize> = Vec::new();
            let mut at_the_first_token = true;
            while !self.at_end_of_statement() {
                // The brace that opens the body of the `if` is not a part of
                // the tail.
                if first
                    && depth == 0
                    && self.at_op(&["{"])
                    && (at_the_first_token
                        || self
                            .tokens
                            .get(self.position + 1)
                            .is_none_or(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Eof)))
                {
                    break;
                }
                at_the_first_token = false;
                let token = self.next();
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the tail of the `if` of the v1 is read as an expression, and
                // the semicolon that is glued to the token that comes before it
                // is an illegal character in an expression: the `if a;b` and
                // the `if (1) x;y` are refused with "The leftmost character
                // above is illegal in an expression." and the symbol that
                // begins at the semicolon.
                //
                // The text of the refusal is the symbol that begins at the
                // semicolon: the `;b` of the `if a;b,b = 1` and the `;` of the
                // `if a;`.
                //
                // The hash is not one of them: the `if (1) #x` is a script that
                // loads.
                if token.kind == TokenKind::Op && token.value == ";" {
                    return Err(self.the_error_of_the_illegal_character(self.position - 1, true));
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the tail of the `if` of the v1 is read as an expression, and
                // the backslash that is a letter of a name in it is an illegal
                // character in an expression: the `if (1) FileAppend, a\b;c, *`
                // is refused with "The leftmost character above is illegal in
                // an expression." and the symbol that begins at the backslash.
                //
                // The complaint of the backslash comes before the complaint of
                // the semicolon, because the backslash is in the name that
                // comes before it.
                if token.kind == TokenKind::Name
                    && let Some(refusal) = self.the_refusal_of_the_backslash(&token) {
                        return Err(refusal);
                    }
                if token.kind == TokenKind::Op {
                    match token.value.as_str() {
                        "(" | "[" | "{" => depth += 1,
                        ")" | "]" | "}" => depth = depth.saturating_sub(1),
                        "," if depth == 0 => {
                            if first_parameter.is_none() {
                                first_parameter = Some(self.position);
                            }
                            last_parameter = self.position;
                            // The place of the comma itself: the item that
                            // comes before it ends there.
                            the_commas.push(self.position - 1);
                        }
                        _ => {}
                    }
                }
            }
            let end = self.position;
            if first {
                // The items of the tail are the texts that come after the
                // commas of the line of the condition.
                commas = the_commas;
                end_of_the_first_line = end;
            }
            // The expression of the tail is the last parameter of the line,
            // and the parameter that continues on the line that comes is the
            // first one of it.
            let parameter = if first {
                (last_parameter, end)
            } else {
                (start, first_parameter.unwrap_or(end))
            };
            first = false;
            // The expression of the tail ends with an operator: it continues
            // on the line that comes, and the line that comes is not a
            // statement of its own.
            if !self.the_text_ends_with_an_operator(parameter.0, parameter.1) {
                break;
            }
            if self.peek().kind != TokenKind::Newline {
                break;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the line of the `else` is not a part of the tail: the `else`
            // is the other side of the `if`, and the `if (1) FileAppend, A,
            // *` with an `else` under it is refused with "ELSE with no
            // matching IF". The parser stays at the end of the line of the
            // condition, and the body of the `if` is the line that comes.
            let mut look = self.position;
            while self
                .tokens
                .get(look)
                .map(|token| token.kind == TokenKind::Newline)
                .unwrap_or(false)
            {
                look += 1;
            }
            let the_else_comes_next = self
                .tokens
                .get(look)
                .map(|token| {
                    token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("else")
                })
                .unwrap_or(false);
            if the_else_comes_next && self.dialect.the_command_is_the_else("else") {
                break;
            }
            if self.tokens.get(look).is_some_and(|token| token.kind == TokenKind::Op && token.value == "{") {
                break;
            }
            // The line that comes is a part of the tail, and the empty lines
            // between the two are not.
            took_a_line = true;
            self.skip_newlines();
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the line that comes with the tail is an action, and the line
            // that holds no action is refused.
            self.the_line_of_the_tail_is_an_action()?;
            if self.at_end_of_statement() {
                break;
            }
        }
        // The items of the tail are read after it, and the read of them may
        // take the line that comes: the `if (0) x := 1, y := 3` with a `+ 4`
        // under it writes the variable "y" with the value 7.
        let end_of_the_tail = self.position;
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
        // the tail of the `if` of the v1 is read as an expression, and the
        // names of it are the names of variables: the `if (1) FileAppend,
        // a`b, *` is refused with "The following variable name contains an
        // illegal character:" and the name that the escape made.
        //
        // The complaint of a character of the expression comes before the
        // complaint of the name: the `if (1) FileAppend, a`b;c, *` is refused
        // with the symbol that begins at the semicolon, and not with the name.
        self.the_refusal_of_a_name_of_the_tail_of_the_if(start_of_the_tail, end_of_the_tail)?;
        let items = self.the_items_of_the_tail_of_the_v1(&commas, end_of_the_first_line)?;
        if self.position < end_of_the_tail {
            self.position = end_of_the_tail;
        }
        Ok((took_a_line, items))
    }

    /// The refusal of a name of the tail of the `if` of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the tail
    /// of the `if` is read as an expression, and the names of it are the names
    /// of variables: the `if (1) FileAppend, a`b, *` is refused with "The
    /// following variable name contains an illegal character:" and the name
    /// that the escape made.
    ///
    /// The name of a function is not the name of a variable, and the v1 does
    /// not refuse it: the `if (1) FileAppend, a`b(1), *` is refused with "Call
    /// to nonexistent function.".
    ///
    /// The name that carries a percent sign is a text and not the name of a
    /// variable: the `if (1) FileAppend, a`%b, *` is a script that loads.
    pub(super) fn the_refusal_of_a_name_of_the_tail_of_the_if(
        &self,
        start: usize,
        end: usize,
    ) -> Result<(), SyntaxError> {
        for index in start..end {
            let token = &self.tokens[index];
            if token.kind != TokenKind::Name {
                continue;
            }
            // The name of a function is not the name of a variable.
            let is_a_call = self
                .tokens
                .get(index + 1)
                .map(|next| next.value == "(" && !next.spaced)
                .unwrap_or(false);
            if is_a_call {
                continue;
            }
            // The name that carries a percent sign is a text and not the name
            // of a variable.
            if the_name_carries_a_percent_sign(&token.value) {
                continue;
            }
            if let Some(refusal) = self.the_refusal_of_the_name(token) {
                return Err(refusal);
            }
        }
        Ok(())
    }

    /// The line that comes with the tail of the `if` of the v1 is an action.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// line that holds no action is refused: the `if (0) x := 1, FileAppend,
    /// A, *` with a `B` under it is a "This line does not contain a
    /// recognized action. Specifically: B". The line is read as a statement
    /// to know it, and the state of the parser is put back where it was: the
    /// line is a part of the tail, and not a statement of its own.
    pub(super) fn the_line_of_the_tail_is_an_action(&mut self) -> Result<(), SyntaxError> {
        if self.at_end_of_statement() {
            return Ok(());
        }
        let state = self.the_state_is_kept();
        let read = self.parse_statement();
        self.the_state_is_restored(state);
        read.map(|_| ())
    }

    /// The items of the tail of the `if` of the v1: the texts that come
    /// after the commas of the line of the condition.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    ///
    /// - The items are expressions, and they are evaluated whether the
    ///   condition is true or false: the `if (0) x := 1, y := 3` writes the
    ///   variable "y".
    /// - The value of them does not count for the truth of the condition: the
    ///   `if (0) x := 0, y := 3` does not run the body of the `if`.
    /// - The command of the v1 is not run by them: the `if (0) x := 1,
    ///   FileAppend, A1, done` does not write the file. The name of the
    ///   command is a variable when it is read as an expression, and the
    ///   variable has no value.
    /// - A text that is not an expression is the parameter of a command, and
    ///   the v1 does not run it: the `if (0) x := 1, *` is a script that
    ///   loads.
    pub(super) fn the_items_of_the_tail_of_the_v1(
        &mut self,
        commas: &[usize],
        end: usize,
    ) -> Result<Vec<Node>, SyntaxError> {
        let mut items = Vec::new();
        for index in 0..commas.len() {
            // The item begins after the comma and ends at the next one.
            let from = commas[index] + 1;
            let to = if index + 1 < commas.len() {
                commas[index + 1]
            } else {
                end
            };
            // The state of the parser is kept, because the text may not be an
            // expression and the read of it may fail.
            let state = self.the_state_is_kept();
            self.position = from;
            let item = match self.parse_expression() {
                Ok(item) => item,
                Err(error) => {
                    // Measured on the binary of AutoHotkey v1.1.37.02 on
                    // 2026-11-27: the tail of the `if` is read as an
                    // expression, and the percent sign that opens the name of
                    // a variable is refused in it: the `if (1) FileAppend,
                    // a%b, *` is refused with "This parameter contains a
                    // variable name missing its ending percent sign." and the
                    // text "a%b".
                    if the_failure_is_of_the_percent_sign(&error) {
                        return Err(error);
                    }
                    // The text is not an expression: the v1 reads it as the
                    // parameter of a command, and the command is not run.
                    self.the_state_is_restored(state);
                    break;
                }
            };
            // The expression that stops before the end of the item is not the
            // whole of it: the text after it is the parameter of a command.
            if self.position < to {
                self.the_state_is_restored(state);
                break;
            }
            items.push(item);
        }
        self.in_the_legacy_list = false;
        Ok(items)
    }

    /// The state of the parser is kept, so that it may be put back where it
    /// was.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// tail of the `if` of the v1 is a text that the v1 reads as the
    /// parameters of a command when it is not an expression, and the read of
    /// it may fail. The state is kept so that the failure does not leave the
    /// parser in a strange place.
    pub(super) fn the_state_is_kept(&self) -> TheStateOfTheParser {
        TheStateOfTheParser {
            position: self.position,
            statement_start: self.statement_start,
            expressions: self.expressions.len(),
            pending_literal: self
                .pending_literal
                .as_ref()
                .map(|pending| (pending.at, pending.line, pending.column)),
            derefs: self.derefs,
            assignments: self.assignments.last().map(|list| list.len()).unwrap_or(0),
            calls: self.calls.len(),
        }
    }

    /// The state of the parser is put back where it was.
    pub(super) fn the_state_is_restored(&mut self, state: TheStateOfTheParser) {
        self.position = state.position;
        self.statement_start = state.statement_start;
        self.expressions.truncate(state.expressions);
        self.pending_literal = state
            .pending_literal
            .map(|(at, line, column)| PendingLiteral { at, line, column });
        self.derefs = state.derefs;
        if let Some(list) = self.assignments.last_mut() {
            list.truncate(state.assignments);
        }
        self.calls.truncate(state.calls);
    }

    /// The symbol that the legacy condition names.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// name of the legacy condition is the symbol that the script wrote and
    /// not the token of it: the semicolon is a part of the symbol, and the
    /// `if a;b = 1` is refused with "The following variable name contains an
    /// illegal character:" and the name "a;b".
    ///
    /// The symbol is the run of the characters that are glued to each other,
    /// and the space ends it. Every character that the v1 does not carry in a
    /// name ends it too -- the point among them -- and the semicolon is the
    /// one that does not. The place that comes with the symbol is the place
    /// of the token that comes after it: the operator of the comparison, or
    /// the word of the form.
    pub(super) fn the_symbol_of_the_legacy_condition(&self) -> (String, usize) {
        let mut end = self.position + 1;
        while let Some(token) = self.tokens.get(end) {
            let is_of_the_symbol = token.kind == TokenKind::Name
                || token.kind == TokenKind::Number
                || (token.kind == TokenKind::Op && token.value == ";");
            if token.spaced || !is_of_the_symbol {
                break;
            }
            end += 1;
        }
        let symbol = self.tokens[self.position..end]
            .iter()
            .map(|token| token.value.as_str())
            .collect::<String>();
        (symbol, end)
    }

    /// The condition of the legacy `if` of the v1: `if x = 1`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    ///
    /// - The legacy `if` compares the value of a variable with the text that
    ///   comes after the operator, and the text is not an expression: the
    ///   `if x = 1 + 1` compares the value of `x` with the text "1 + 1",
    ///   and the condition is false.
    /// - The text is the text of the script, and the spaces that come before
    ///   it and the spaces that come after it are not a part of it.
    /// - The form is the legacy one when a name comes first and a comparison
    ///   of the v1 comes after it: the `if x = 1` is the legacy form, and the
    ///   `if x.y = 1` is not.
    /// - The legacy `if` has no One True Brace: the brace that comes after
    ///   the condition on its line is a part of the text, and the block is
    ///   not opened. The brace that closes the block is unexpected.
    pub(super) fn the_condition_of_a_legacy_if(&mut self) -> Result<Option<Node>, SyntaxError> {
        // The name of the variable and the comparison that comes after it.
        let Some(name) = self.tokens.get(self.position) else {
            return Ok(None);
        };
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the names of the v1 may begin with a number, and the number that
        // comes first in the legacy `if` is the name of a variable: the
        // `if 1 = 1` compares the variable "1" with the text "1", and the
        // variable "1" has no value, and the condition is false. The
        // number is a name when the text of it has no point: the `if 1.0 =
        // 1.0` is the form of the expression, and the `if 0x0 = 0x0` is
        // the legacy one.
        if name.kind != TokenKind::Name
            && !(name.kind == TokenKind::Number
                && crate::v1::is_the_name_of_a_variable(&name.value))
        {
            return Ok(None);
        }
        // The name is taken before the parser writes, because the tokens are
        // borrowed while it is read.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // name of the legacy condition is the symbol that the script wrote
        // and not the token of it: the semicolon is a part of the symbol, and
        // the `if a;b = 1` is refused with "The following variable name
        // contains an illegal character:" and the name "a;b".
        let (name_of_the_variable, end_of_the_name) = self.the_symbol_of_the_legacy_condition();
        let line_of_the_variable = name.line;
        let column_of_the_variable = name.column;
        let Some(operator) = self.tokens.get(end_of_the_name) else {
            return Ok(None);
        };
        if operator.kind != TokenKind::Op {
            // The forms of the legacy `if` that are not a comparison:
            // the `between`, the `in` and the `contains`.
            return self.the_form_of_a_legacy_if(
                name_of_the_variable,
                line_of_the_variable,
                column_of_the_variable,
                end_of_the_name,
            );
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // legacy `if` reads the operator from the source, and the `==` of the
        // v2 is not one of the operators of it: the `=` is the operator, and
        // the second equal sign is a part of the text.
        let (op, the_text_begins_with_an_equal_sign) = match operator.value.as_str() {
            "=" => (BinaryOp::Equal, false),
            "==" => (BinaryOp::Equal, true),
            "!=" => (BinaryOp::NotEqual, false),
            "!==" => (BinaryOp::NotEqual, true),
            "<>" => (BinaryOp::NotEqual, false),
            "<" => (BinaryOp::Less, false),
            ">" => (BinaryOp::Greater, false),
            "<=" => (BinaryOp::LessEqual, false),
            ">=" => (BinaryOp::GreaterEqual, false),
            _ => return Ok(None),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // name of the legacy condition is the name of a variable, and the name
        // of the v1 may not carry an illegal character: the `if a\b = 1` is
        // refused with "The following variable name contains an illegal
        // character:" and the name "a\b", and the `if a"b" = 1` with the name
        // "a"b"".
        //
        // The check is here and not before: the `if a\b` is not the legacy
        // form, and the complaint of it is the complaint of the expression.
        if let Some(refusal) = self.the_refusal_of_the_text_of_a_name(
            &name_of_the_variable,
            line_of_the_variable,
            column_of_the_variable,
        ) {
            return Err(refusal);
        }
        // The name and the comparison are read, and the text of the right side
        // is the rest of the line.
        self.position = end_of_the_name + 1;
        let start = self.position;
        let mut end = start;
        while end < self.tokens.len() && self.tokens[end].kind != TokenKind::Newline {
            end += 1;
        }
        let mut text = if end == start {
            String::new()
        } else {
            self.the_verbatim_source(start, end)
        };
        if the_text_begins_with_an_equal_sign {
            // The second equal sign is a part of the text.
            text = format!("={text}");
        }
        let text = text.trim();
        // Measured on the binary of v1.1.37.02: the text of the comparison is
        // read with the escape character of its line -- with a
        // `#EscapeChar \` the `if x = a\%b` is the text "a%b".
        let text = self.the_text_with_the_escape_of_the_line(text, line_of_the_variable);
        // The newline of the line stays where it is: the body of the legacy
        // `if` is the line that comes.
        self.position = end;
        Ok(Some(Node::LegacyComparison {
            left: Box::new(Node::Var {
                name: name_of_the_variable,
                line: line_of_the_variable,
            }),
            op,
            text,
            line: line_of_the_variable,
        }))
    }

    /// The form of the legacy `if` of the v1 that is not a comparison: the
    /// `between`, the `in` and the `contains`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    ///
    /// - The form is the legacy one when the name of a variable comes
    ///   first and the word of the form comes after it: the `if x in a, b`
    ///   is the legacy form, and the `if x.y in a, b` is not.
    /// - The `not` may come before the word, and it turns the answer
    ///   around: the `if x not in a, b` is the same form with the other
    ///   answer.
    /// - The words are the words of the dialect and not the case of the
    ///   script: the `if x IN a, b` is the same form.
    /// - The texts of the form are the texts of the script and not
    ///   expressions, and they go through the legacy substitution: the
    ///   `if x in %y%` asks whether the value of `x` is the value of `y`.
    /// - The list of the `in` and of the `contains` is cut at the commas,
    ///   and the spaces around them are a part of the item: the `if x in
    ///   a, b` asks whether the value of `x` is "a" or " b".
    /// - Two commas in a row are one comma in the item, and the item goes
    ///   on: the `if x in a,,b` asks whether the value of `x` is "a,b".
    pub(super) fn the_form_of_a_legacy_if(
        &mut self,
        name_of_the_variable: String,
        line_of_the_variable: u32,
        column_of_the_variable: u32,
        word_at: usize,
    ) -> Result<Option<Node>, SyntaxError> {
        // The word of the form, and the `not` that may come before it.
        let mut at = word_at;
        let mut negated = false;
        let Some(token) = self.tokens.get(at) else {
            return Ok(None);
        };
        if token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("not") {
            negated = true;
            at += 1;
        }
        let Some(token) = self.tokens.get(at) else {
            return Ok(None);
        };
        if !matches!(token.kind, TokenKind::Name | TokenKind::Keyword) {
            return Ok(None);
        }
        let word = token.value.to_ascii_lowercase();
        let form = match word.as_str() {
            "between" => LegacyForm::Between,
            "in" => LegacyForm::In,
            "contains" => LegacyForm::Contains,
            "is" => LegacyForm::Is,
            _ => return Ok(None),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // `not` that comes before the word of the form is a form of the v1 for
        // the `in`, the `contains` and the `between`, and it is not one for
        // the `is`: the `if x not is 1` is refused with "This line does not
        // contain a recognized action." and the line of the condition with the
        // word "not" replaced by a comma and by the spaces that keep the
        // length of the line.
        if form == LegacyForm::Is && negated {
            return Err(self.the_error_of_the_not_before_the_is(
                line_of_the_variable,
                at - 1,
            ));
        }
        // The text of the form is the text that comes after the word, and
        // it is the text of the script and not an expression.
        let mut start = at + 1;
        // Measured on the binary of v1.1.37.02: the `not` of the `is` comes
        // after the word: the `if x is not Integer` is the negated form.
        if form == LegacyForm::Is
            && let Some(next) = self.tokens.get(start)
                && next.kind == TokenKind::Keyword && next.value.eq_ignore_ascii_case("not") {
                    negated = true;
                    start += 1;
                }
        let mut end = start;
        while end < self.tokens.len() && self.tokens[end].kind != TokenKind::Newline {
            end += 1;
        }
        let text = if end == start {
            String::new()
        } else {
            self.the_verbatim_source(start, end)
        };
        // The texts of the form.
        let texts = match form {
            LegacyForm::Between => {
                // The text is cut at the word "and", and the two bounds
                // are the texts that come around it.
                let Some((low, high)) = the_bounds_of_a_between(&text) else {
                    return Err(self.the_error_of_the_between(
                        line_of_the_variable,
                        at - usize::from(negated),
                    ));
                };
                // Measured on the binary of v1.1.37.02: the bounds are read
                // with the escape character of their line -- with a
                // `#EscapeChar \` the `if x between 1\2 and 20` is the bound
                // "12".
                vec![
                    self.the_text_with_the_escape_of_the_line(&low, line_of_the_variable),
                    self.the_text_with_the_escape_of_the_line(&high, line_of_the_variable),
                ]
            }
            LegacyForm::In | LegacyForm::Contains => {
                // The list is the text that comes after the word, and it
                // is not there when it is empty.
                if text.trim().is_empty() {
                    let name_of_the_form = if negated {
                        format!("not {word}")
                    } else {
                        word.clone()
                    };
                    return Err(self.the_error_of_the_list(
                        line_of_the_variable,
                        at - usize::from(negated),
                        &name_of_the_form,
                    ));
                }
                // Measured on the binary of v1.1.37.02: the list is cut at
                // every comma, whatever the escape of the line carries -- the
                // `if x in a\,b` of a `#EscapeChar \` is the two items "a\"
                // and "b" -- and every item is read with the escape character
                // of the line: the `if x in a\%b` is the item "a%b".
                the_items_of_a_list(text.trim())
                    .into_iter()
                    .map(|item| {
                        self.the_text_with_the_escape_of_the_line(&item, line_of_the_variable)
                    })
                    .collect()
            }
            LegacyForm::Is => {
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the text of the type is the text of the script that comes
                // after the word of the form, and the escapes of it are made:
                // the `if x is a`b` is refused with "Parameter #2 invalid."
                // and the "a<backspace>". The comment that ends the line is
                // not a part of it: the `if x is 1 ; comment` is refused with
                // the "1". The `not` that comes after the word is the negation
                // of the form, and the text that is named is the type and not
                // the `not`.
                let word_of_the_type = if negated { at + 1 } else { at };
                let kind = self.the_text_of_the_type(line_of_the_variable, word_of_the_type);
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the type that is not there wants a parameter, and the name of
                // the form is the word of the form with the `not` that comes
                // after it: the `if x is` is refused with "\"is\" requires at
                // least 2 parameters." and the text of the condition up to the
                // word, and the `if x is not` with the name "is not".
                if kind.is_empty() {
                    let name_of_the_form = if negated { "is not" } else { "is" };
                    return Err(self.the_error_of_the_list(
                        line_of_the_variable,
                        at,
                        name_of_the_form,
                    ));
                }
                // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
                // the name of the variable is looked at before the type of it
                // is: the `if a;b is 1` is refused with "The following variable
                // name contains an illegal character:" and not with "Parameter
                // #2 invalid.".
                if let Some(refusal) = self.the_refusal_of_the_text_of_a_name(
                    &name_of_the_variable,
                    line_of_the_variable,
                    column_of_the_variable,
                ) {
                    return Err(refusal);
                }
                // Measured on the binary of v1.1.37.02: when the type contains
                // a variable deref (`if var is %mytype%`), the percent signs
                // are checked at load time and the type name is resolved at
                // runtime.
                if kind.contains('%') {
                    if let Some(refusal) = self
                        .dialect
                        .the_refusal_of_the_percent_sign_of_a_parameter(2, &kind)
                    {
                        return Err(self.error(refusal));
                    }
                } else if !crate::v1::the_type_of_the_is_is_known(&kind) {
                    // Measured on the binary of AutoHotkey v1.1.37.02 on
                    // 2026-11-27: the complaint names the type that was
                    // written, and the text of it is the text of the script:
                    // the `if x is 1` is refused with "Parameter #2 invalid."
                    // and the "1", and the `if x is 1 or 2` with the "1 or 2".
                    return Err(self.error(format!(
                        "Parameter #2 invalid.\n     Specifically: {kind}"
                    )));
                }
                vec![kind]
            }
        };
        // The newline of the line stays where it is: the body of the legacy
        // `if` is the line that comes.
        self.position = end;
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // name of the legacy condition is the name of a variable, and the name
        // of the v1 may not carry an illegal character: the `if a\b in c` is
        // refused with "The following variable name contains an illegal
        // character:" and the name "a\b".
        //
        // The check is here and not before: the complaint of the form comes
        // first -- the `if a\b between c, d` is refused with "BETWEEN
        // requires the word AND.".
        if let Some(refusal) = self.the_refusal_of_the_text_of_a_name(
            &name_of_the_variable,
            line_of_the_variable,
            column_of_the_variable,
        ) {
            return Err(refusal);
        }
        Ok(Some(Node::LegacyMatch {
            left: Box::new(Node::Var {
                name: name_of_the_variable,
                line: line_of_the_variable,
            }),
            form,
            texts,
            negated,
            line: line_of_the_variable,
        }))
    }

    /// The refusal of the `between` of the legacy `if` when the word `and`
    /// is not there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// complaint names the word that is missing, and the line that follows
    /// is the line of the condition with the word of the form replaced by
    /// a comma and the bound at the end of it.
    pub(super) fn the_error_of_the_between(&self, line: u32, word_at: usize) -> SyntaxError {
        let before = self.the_source_before_the_word(line, word_at);
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // text that is named is the line of the script, and the word of the
        // form is replaced by a comma and by the spaces that keep the length
        // of the line: the `if a`b between c, d` is refused with the text
        // "if a`b ,       c, d", and the name that the escape made is
        // shorter than the name that the script wrote.
        //
        // The bound that is not there is padded too: the `if x between` is
        // refused with the six spaces that the word of the form takes.
        let word = self
            .tokens
            .get(word_at)
            .map(|token| token.value.chars().count())
            .unwrap_or(7);
        let rest = self.the_source_after_the_word(line, word_at);
        let named = format!(
            "{before},{:padding$}{rest}",
            "",
            padding = word.saturating_sub(1)
        );
        self.error(format!(
            "BETWEEN requires the word AND.\n     Specifically: {named}"
        ))
    }

    /// The refusal of the `not` that comes before the `is` of the legacy `if`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// `not` that comes before the word of the form is a form of the v1 for
    /// the `in`, the `contains` and the `between`, and it is not one for the
    /// `is`: the `if x not is 1` is refused with "This line does not contain a
    /// recognized action." and the line of the condition with the word "not"
    /// replaced by a comma and by the spaces that keep the length of the line.
    pub(super) fn the_error_of_the_not_before_the_is(&self, line: u32, word_at: usize) -> SyntaxError {
        let before = self.the_source_before_the_word(line, word_at);
        let word = self
            .tokens
            .get(word_at)
            .map(|token| token.value.chars().count())
            .unwrap_or(3);
        let rest = self.the_source_after_the_word(line, word_at);
        let named = format!(
            "{before},{:padding$}{rest}",
            "",
            padding = word.saturating_sub(1)
        );
        self.error(format!(
            "This line does not contain a recognized action.\n     Specifically: {named}"
        ))
    }

    /// The text of the script that comes after the word of the form.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// spaces that come after the word are a part of it, and the comment
    /// that ends the line is not: the `if x between<TAB>1` is refused with
    /// the tab in it, and the `if x between 1 ; comment` is refused with the
    /// "1" and not with the comment.
    pub(super) fn the_source_after_the_word(&self, line: u32, word_at: usize) -> String {
        let Some(word) = self.tokens.get(word_at) else {
            return String::new();
        };
        let Some(source) = self.lines.get(line.saturating_sub(1) as usize) else {
            return String::new();
        };
        let flag = self.the_comment_flag_of_the_line(line);
        let escape = self.the_escape_char_of_the_line(line);
        let characters: Vec<char> = source.chars().collect();
        let from = word.column.saturating_sub(1) as usize + word.value.chars().count();
        let mut index = from;
        let mut escaped = false;
        while index < characters.len() {
            let character = characters[index];
            if escaped {
                // The character that the escape carries is a literal one, and
                // the comment flag is not a comment there.
                escaped = false;
                index += 1;
                continue;
            }
            if character == escape {
                escaped = true;
                index += 1;
                continue;
            }
            // The comment flag begins a comment when it is at the start of the
            // line or when a space comes before it.
            if the_comment_flag_begins_at(&characters, index, &flag)
                && (index == 0 || matches!(characters[index - 1], ' ' | '\t'))
            {
                break;
            }
            index += 1;
        }
        if from > index {
            return String::new();
        }
        characters[from..index]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    /// The text of the type of the `is` of the legacy condition of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// text of the type is the text of the script that comes after the word of
    /// the form, and the escapes of it are made: the `if x is a`b` is refused
    /// with "Parameter #2 invalid." and the "a<backspace>", and the `if x is
    /// a`;b` with the "a;b". The comment that ends the line is not a part of
    /// the text: the `if x is 1 ; comment` is refused with the "1".
    ///
    /// The escape at the end of the line carries nothing: the `if x is
    /// Integer`` is a script that loads, and the type of it is the "Integer".
    pub(super) fn the_text_of_the_type(&self, line: u32, word_at: usize) -> String {
        let source = self.the_source_after_the_word(line, word_at);
        let source = source.trim();
        let escape = self.the_escape_char_of_the_line(line);
        let mut result = String::with_capacity(source.len());
        let mut characters = source.chars();
        while let Some(character) = characters.next() {
            if character == escape {
                if let Some(next) = characters.next() {
                    result.push(self.dialect.the_escape_of_the_dialect(next));
                }
                // The escape at the end of the line carries nothing: the
                // line ends there, and the escape is dropped.
                continue;
            }
            result.push(character);
        }
        result
    }

    /// The refusal of the list of the legacy `if` when it is not there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// complaint names the word of the form, and the line that follows is
    /// the line of the condition up to the word.
    pub(super) fn the_error_of_the_list(&self, line: u32, word_at: usize, word: &str) -> SyntaxError {
        let before = self.the_source_before_the_word(line, word_at);
        self.error(format!(
            "\"{word}\" requires at least 2 parameters.\n     Specifically: {}",
            before.trim_end()
        ))
    }

    /// The source of the line of the condition up to the word of the form.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text is the text of the script, and the spaces that come before the
    /// word are a part of it.
    pub(super) fn the_source_before_the_word(&self, line: u32, word_at: usize) -> String {
        let start = self
            .tokens
            .iter()
            .position(|token| token.line == line)
            .unwrap_or(0);
        let Some(first) = self.tokens.get(start) else {
            return String::new();
        };
        let Some(word) = self.tokens.get(word_at) else {
            return String::new();
        };
        let Some(source) = self.lines.get(first.line as usize - 1) else {
            return String::new();
        };
        let chars: Vec<char> = source.chars().collect();
        let from = first.column.saturating_sub(1) as usize;
        let to = word.column.saturating_sub(1) as usize;
        if from >= to || to > chars.len() {
            return String::new();
        }
        // The spaces that come before the word are a part of the text.
        chars[from..to].iter().collect()
    }

    /// Whether the text that ends at `end` ends with an operator.
    ///
    /// The last token of the text is the one that is looked at, and the
    /// operator is the one that makes the expression of the v1 continue on
    /// the line that comes.
    pub(super) fn the_text_ends_with_an_operator(&self, from: usize, end: usize) -> bool {
        let mut at = end;
        while at > from {
            at -= 1;
            let token = &self.tokens[at];
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                continue;
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the assignment of the v1 is an operator for the tail: the `if
            // (0) x := 1, y :=` takes the line that comes with it.
            if self.dialect.the_assignment_continues_the_tail()
                && token.kind == TokenKind::Op
                && token.value == ":="
            {
                return true;
            }
            // Measured on the binary of v1.1.37.02: the
            // asterisk of a parameter of a command of the v1 is a text and
            // not the multiplication: the `if (1) FileAppend, tail, *` has
            // a tail that ends there, and the statement that comes after it
            // is a statement of its own. The tail that begins with a
            // command of the v1 is a line of texts.
            if self.dialect.policy().parser.legacy_commands
                && let Some(Token {
                    kind: TokenKind::Name,
                    value,
                    ..
                }) = self.tokens.get(from)
                {
                    let name = value.to_lowercase();
                    let carried = self.the_builtins_of_the_name(&name).iter().any(|builtin| {
                        builtin.kind == crate::builtins::BuiltinKind::Command
                    });
                    if carried {
                        return false;
                    }
                }
            return the_token_is_an_operator(token);
        }
        false
    }

    /// The condition of an `if`, with the control flow that may come inside
    /// the line of it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `if` and the `while` may come inside the line of the condition of an
    /// `if`: the `if (0) if (1) x := 1` is accepted.
    pub(super) fn the_condition_of_an_if(&mut self) -> Result<Node, SyntaxError> {
        let was = self.in_the_condition_of_an_if;
        let was_header = self.in_block_header;
        self.in_the_condition_of_an_if = true;
        self.in_block_header = true;
        let condition = self.the_expression_of_a_statement();
        self.in_the_condition_of_an_if = was;
        self.in_block_header = was_header;
        // Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the
        // character that follows the condition is an illegal character in an
        // expression, and the complaint of it comes before the one of the
        // body that is not there: the `if a\b` is refused with "Illegal
        // character in expression." and the text that begins at the
        // backslash.
        if condition.is_ok()
            && let Some(error) = self.the_refusal_of_the_backslash_that_follows() {
                return Err(error);
            }
        condition
    }

    /// The condition of a construct, when the failure of it is not reported.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not report the failure of the condition of an `if` or of a
    /// `while`: the `if := 5` and the `if 1 := 5` are accepted, the
    /// condition is false, and the body of the construct does not run. The
    /// failure of a bracket that is not closed is reported: the `if (x` is
    /// refused with "Missing ")"", and the `if [1` with "Missing "]"".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// failure of a character of the condition is reported, and the failure
    /// of the condition as an expression is not: the `if (a\b = 1)` is
    /// refused with "The leftmost character above is illegal in an
    /// expression." and the symbol that begins at the backslash, and the
    /// `if (a"b")` with "The following variable name contains an illegal
    /// character:" and the name "a"b"".
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-27: the script is
    /// loaded in two phases, and the refusal of the load is the one that is
    /// reported. The condition of a construct that fails is the refusal of
    /// the load: the `if x is` is refused with "Unexpected \"If\"" and the
    /// line of the `if`, and not with the complaint of the expression of it
    /// ("Missing operand."). The word of the construct is the one that
    /// names it: the `while 1 +` is refused with "Unexpected \"While\"".
    pub(super) fn the_condition_that_is_not_reported(
        &mut self,
        line: u32,
        kind: &str,
        condition: Result<Node, SyntaxError>,
    ) -> Result<Node, SyntaxError> {
        match condition {
            Ok(condition) => Ok(condition),
            Err(error) => {
                if !self.dialect.the_failure_of_a_condition_is_not_reported()
                    || error.message.starts_with("Missing \"")
                    || error.message.starts_with("Missing close-quote")
                    || error.message.starts_with("Unsupported method call syntax.")
                    || the_failure_is_of_a_character(&error)
                    || the_failure_is_of_the_percent_sign(&error)
                {
                    // The operand that is not there is at the end of the line
                    // of the condition, and the expression could not go on to
                    // the line that comes: the body of the construct is not
                    // there either, and the construct names itself.
                    if self.dialect.the_failure_of_a_condition_is_the_refusal_of_the_load()
                        && error.message.starts_with("Missing operand.")
                    {
                        return Err(self.the_error_of_the_body_that_is_not_there(kind, line));
                    }
                    return Err(error);
                }
                // The line of the condition is over, and the body of the
                // construct is the line that comes.
                self.position = the_end_of_the_line_of(self, self.position);
                Ok(Node::Literal {
                    value: LiteralValue::Integer(0),
                    line,
                })
            }
        }
    }

    /// The `if` or the `while` that comes inside the line of the condition of
    /// an `if`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// construct has no body of its own: its condition is a part of the
    /// condition that holds it, and the line that comes after is the body of
    /// the `if` that holds it. The v1 refuses the brace that comes after it
    /// with "Unexpected \"{\"", and the tree refuses the line with
    /// "Unexpected \"If\"".
    pub(super) fn parse_the_control_of_a_condition(&mut self, token: Token) -> Result<Node, SyntaxError> {
        let condition = self.the_expression_of_a_statement()?;
        Ok(Node::LegacyControl {
            condition: Box::new(condition),
            line: token.line,
        })
    }

    pub(super) fn parse_if(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        let mut branches = Vec::new();
        if self.at_end_of_statement() {
            // Measured on the binary of v2.0.19: the `if` needs
            // a condition, and it says so in its own words.
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the `if` of the v1 has no name of its own, and the complaint of
            // it is '"" requires at least 1 parameter. Specifically: if'.
            return Err(self.error(format!(
                "\"{}\" requires at least 1 parameter.\n     Specifically: {}",
                self.dialect
                    .the_name_of_the_word_that_wants_a_parameter("if"),
                the_source_of_the_line(self, token.line)
            )));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // legacy `if` of the v1 compares a variable with the text that comes
        // after the operator, and the text of the rest of the line is the
        // condition of it.
        let legacy = if self.dialect.the_if_may_be_a_legacy_comparison() {
            self.the_condition_of_a_legacy_if()?
        } else {
            None
        };
        // Measured on the binary of v2.0.19: the v2 reads the
        // body of the construct before it reads the condition, and the
        // refusal of a condition that is empty comes after the one of the
        // body.
        let empty = if legacy.is_some() {
            None
        } else {
            self.the_parenthesis_of_a_condition_is_empty()
        };
        // The legacy condition is not moved here: the tail of the `if` is
        // read after it, and the tail of the legacy `if` is not read.
        let the_legacy = legacy.is_some();
        let condition = match legacy {
            Some(condition) => Some(condition),
            None => {
                if empty.is_some() {
                    self.next();
                    self.next();
                    None
                } else {
                    let condition = self.the_condition_of_an_if();
                    Some(self.the_condition_that_is_not_reported(token.line, "If", condition)?)
                }
            }
        };
        self.end_of_block()?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `if` of the v1 takes the text that follows the condition, parses it
        // and does not run it, and the body of it is the line that comes
        // next. The legacy `if` has no tail: the text of the rest of the
        // line is the condition of it.
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the tail of the `if` of the v1 takes the line that comes with it
        // when the text of it ends with an operator, and the `else` that
        // comes after it is the other side of the `if`: the body of the
        // `else` runs whether the condition is true or false.
        let (the_tail_took_a_line, the_items_of_the_tail) =
            if !the_legacy && self.dialect.the_if_may_carry_a_tail() {
                self.the_tail_of_the_if_of_the_v1()?
            } else {
                (false, Vec::new())
            };
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the tail of the `if` of the v1 takes the line that comes with it
        // when the text of it ends with an operator, and the `if` has no
        // body of its own then: the statement that comes after the tail is
        // a statement of its own, and it runs whether the condition is
        // true or false.
        let body = if the_tail_took_a_line {
            Vec::new()
        } else if self.dialect.is_the_v1() && self.the_next_line_begins_with_a_comma() {
            let mut items = Vec::new();
            while self.the_next_line_begins_with_a_comma() || self.at_op(&[","]) {
                self.skip_newlines();
                self.next();
                self.skip_newlines();
                let line = self.peek().line;
                let expr = self.parse_expression()?;
                items.push(Node::Expression {
                    value: Box::new(expr),
                    line,
                });
            }
            self.end_of_statement()?;
            items
        } else {
            self.parse_block("If", token.line)?
        };
        // The `else` that comes right after the tail is the other side of
        // the `if`, and the body of it runs whether the condition is true
        // or false.
        let the_else_is_the_other_side = the_tail_took_a_line;
        let Some(condition) = condition else {
            return Err(self.the_refusal_of_an_empty_parenthesis(&empty.unwrap()));
        };
        branches.push(Branch {
            condition,
            tail: the_items_of_the_tail,
            body,
        });
        let mut otherwise = Vec::new();
        // Whether the `else` is a body and not the branch of an `else if`.
        let mut the_else_is_a_body = false;
        loop {
            self.skip_newlines();
            // Measured on the binary of v2.0.19: the branch of
            // an `if` is written with two words -- `else if` -- and the
            // `elseif` is a name like any other. The branch is a branch of
            // the same `if`.
            if self.at_keyword(&["else"]) {
                // Measured on the binary of v1.1.37.02: the `else` that a
                // parenthesis follows with no space is a call to the function
                // that is named `else`, and it is not the other side of the
                // `if`: the `if 1 { } else(something)` is refused with "Call
                // to nonexistent function." at the line of the word, and the
                // statement is the one that comes after the `if`.
                if self.dialect.the_command_is_the_else("else")
                    && (self.the_parenthesis_is_glued_to_the_word()
                        || self.the_else_is_the_name_of_a_variable())
                {
                    break;
                }
                let keyword = self.next();
                // The v1 takes the parenthesis: what comes after the `else` is
                // the statement of its body, and the `if 1 { } else
                // (something)` loads.
                if !self.dialect.the_command_is_the_else("else") {
                    self.the_construct_takes_no_parenthesis(keyword.line)?;
                }
                self.end_of_block()?;
                if self.the_if_of_an_else_if_comes_next() {
                    self.skip_newlines();
                    let branch = self.next();
                    // The legacy `if` of the v1 is the legacy one here too:
                    // the condition of it is the text of the rest of the
                    // line.
                    let legacy = if self.dialect.the_if_may_be_a_legacy_comparison() {
                        self.the_condition_of_a_legacy_if()?
                    } else {
                        None
                    };
                    let empty = if legacy.is_some() {
                        None
                    } else {
                        self.the_parenthesis_of_a_condition_is_empty()
                    };
                    let the_legacy = legacy.is_some();
                    let condition =
                        match legacy {
                            Some(condition) => Some(condition),
                            None => {
                                if empty.is_some() {
                                    self.next();
                                    self.next();
                                    None
                                } else {
                                    let condition = self.the_condition_of_an_if();
                                    Some(self.the_condition_that_is_not_reported(
                                        branch.line,
                                        "If",
                                        condition,
                                    )?)
                                }
                            }
                        };
                    self.end_of_block()?;
                    let (the_tail_took_a_line, the_items_of_the_tail) =
                        if !the_legacy && self.dialect.the_if_may_carry_a_tail() {
                            self.the_tail_of_the_if_of_the_v1()?
                        } else {
                            (false, Vec::new())
                        };
                    let body = if the_tail_took_a_line {
                        Vec::new()
                    } else {
                        self.parse_block("If", branch.line)?
                    };
                    let Some(condition) = condition else {
                        return Err(self.the_refusal_of_an_empty_parenthesis(&empty.unwrap()));
                    };
                    branches.push(Branch {
                        condition,
                        tail: the_items_of_the_tail,
                        body,
                    });
                    continue;
                }
                otherwise = if self.dialect.the_command_is_the_else("else") {
                    self.the_body_of_the_else_of_the_v1(keyword.line)?
                } else {
                    self.parse_block("Else", keyword.line)?
                };
                the_else_is_a_body = true;
            }
            break;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the body of the `else` runs whether the condition is true or
        // false, and the tree puts it in the two sides of the `if` so
        // that it runs in both of them.
        if the_else_is_the_other_side && the_else_is_a_body
            && let Some(branch) = branches.first_mut() {
                branch.body = otherwise.clone();
            }
        Ok(Node::If {
            branches,
            otherwise,
            line: token.line,
        })
    }

    /// Whether the `if` of an `else if` comes next.
    ///
    /// Measured on the binary of v2.0.19: the branch of an `if`
    /// is written with two words, and the `if` may be on the line of the
    /// `else` or on the one after it.
    pub(super) fn the_if_of_an_else_if_comes_next(&self) -> bool {
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        self.tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("if"))
            .unwrap_or(false)
    }

    pub(super) fn parse_switch(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        // Measured on the binary of v1.1.37.02: the v1 accepts the optional
        // command comma after `Switch` (`Switch, num {` is `Switch num {`).
        if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
            self.next();
        }
        // Measured on the binary of v2.0.33: the subject may be left out;
        // the cases are then the conditions, and the first one that is true
        // is the one that runs (`Switch { Case x > 1: ... }`).
        let mut bare = self.at_op(&["{"]);
        if !bare && self.peek().kind == TokenKind::Newline {
            let mut at = self.position;
            while self
                .tokens
                .get(at)
                .is_some_and(|tok| tok.kind == TokenKind::Newline)
            {
                at += 1;
            }
            if self
                .tokens
                .get(at)
                .is_some_and(|tok| tok.kind == TokenKind::Op && tok.value == "{")
            {
                self.position = at;
                bare = true;
            }
        }
        if !bare && self.at_end_of_statement() {
            return Err(SyntaxError {
                message: "Unexpected \"Switch\"".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of v2.0.19: the v2 reads the
        // body of the switch before it reads the subject, and the refusal
        // of a subject that is an empty parenthesis comes after the one of
        // the body.
        let empty = self.the_parenthesis_of_a_condition_is_empty();
        let subject = if bare {
            None
        } else if empty.is_some() {
            self.next();
            self.next();
            None
        } else {
            let was_header = self.in_block_header;
            self.in_block_header = true;
            let result = self.the_expression_of_a_statement();
            self.in_block_header = was_header;
            Some(result?)
        };
        // Measured on the binary of the v2.0.33: the second parameter of the
        // switch is the sense of the case of the comparison: the
        // `switch x, "On"` compares the texts with the case of them, and the
        // tree refused the switch with "Unexpected "Switch"".
        let case_sense = if self.at_op(&[","]) {
            self.position += 1;
            Some(Box::new(self.the_expression_of_a_statement()?))
        } else {
            None
        };
        self.end_of_block()?;
        self.skip_newlines();
        if !self.at_op(&["{"]) {
            // Measured on the binary of v2.0.19: the switch
            // needs the braces, and it names what it found instead.
            let token = self.peek().clone();
            let message =
                if token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("case") {
                    "Unexpected \"Case\"".to_string()
                } else {
                    "Unexpected \"Switch\"".to_string()
                };
            return Err(SyntaxError {
                message,
                line: token.line,
                column: token.column,
            });
        }
        let open_at = self.position;
        let open = self.expect_op("{")?;
        // Measured on the binary of v2.0.19: the content of
        // the switch may begin on the line of the brace that opens it, and
        // the switch refuses it when the brace is not at the start of its
        // line.
        if !self.the_body_begins_on_the_next_line()
            && !self.the_brace_at_is_at_the_start_of_its_line(open_at)
        {
            return Err(self.error(self.the_message_of_the_opening_brace("Switch", open.line)));
        }
        let mut cases = Vec::new();
        // Measured on the binary of v2.0.19: the v2 reads the
        // body of the case before it refuses the values that are empty, and
        // the refusal waits for the body of the switch.
        let mut waiting: Option<SyntaxError> = None;
        loop {
            self.skip_newlines();
            if self.at_op(&["}"]) {
                self.the_closing_brace_is_refused(open_at)?;
                self.position += 1;
                break;
            }
            if self.at_keyword(&["case"]) {
                self.next();
                // Measured on the binary of v1.1.37.02: `Case, 0:` accepts the
                // optional command comma before its values.
                if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
                    self.next();
                }
                // Measured on the binary of v2.0.19: a case may
                // name many values, and it matches when the subject of the
                // switch is one of them.
                let mut values = Vec::new();
                // Measured on the binary of v2.0.19: the values
                // of a case may be none, and the colon is what says where
                // the label of the case ends.
                if !self.at_op(&[":"]) && !self.at_end_of_statement() {
                    // Measured on the binary of v2.0.19: the
                    // values of a case may be none, and the parenthesis that
                    // is empty is refused with the text that it read -- the
                    // closing parenthesis and not the rest of the line.
                    if let Some(closing) = self.the_parenthesis_of_a_condition_is_empty() {
                        waiting = Some(SyntaxError {
                            message: "Syntax error.\n     Specifically: )".to_string(),
                            line: closing.line,
                            column: closing.column,
                        });
                        self.next();
                        self.next();
                    } else {
                        loop {
                            values.push(self.the_expression_of_a_statement()?);
                            if !self.at_op(&[","]) && self.the_next_line_begins_with_a_comma() {
                                self.skip_newlines();
                            }
                            if !self.at_op(&[","]) {
                                break;
                            }
                            self.position += 1;
                            self.skip_newlines();
                            // The comma at the end of the list adds nothing.
                            if self.at_op(&[":"]) {
                                break;
                            }
                        }
                    }
                }
                let body = self.parse_case_body()?;
                cases.push(Case { values, body });
                continue;
            }
            // Measured on the binary of v2.0.19: the `default`
            // is a name in v2, and the label of the default case is the name
            // and a colon. The name alone is not a label, and the body of
            // the switch says that it wants a case.
            if self.at_the_name("default") && self.a_colon_comes_after() {
                self.next();
                let body = self.parse_case_body()?;
                cases.push(Case {
                    values: Vec::new(),
                    body,
                });
                continue;
            }
            // Measured on the binary of v2.0.19: v2 looks
            // for the brace that closes the switch before it reads the
            // cases, and a switch that is not closed says so.
            if !self.the_closing_brace_is_there() {
                let at = self.peek().clone();
                // Measured on the binary of v2.0.19: the
                // switch that is empty names the statement of it, and the
                // switch that has cases names nothing.
                if cases.is_empty() && at.kind == TokenKind::Eof {
                    return Err(SyntaxError {
                        message: format!(
                            "Missing \"}}\"\n     Specifically: {}",
                            the_source_of_the_line(self, token.line)
                        ),
                        line: at.line,
                        column: at.column,
                    });
                }
                return Err(SyntaxError {
                    message: "Missing \"}\"".into(),
                    line: at.line,
                    column: at.column,
                });
            }
            // A statement that is not a case is refused in the words of v2.
            return Err(self.error("Expected Case/Default."));
        }
        let subject = match subject {
            Some(subject) => Some(Box::new(subject)),
            None if bare => None,
            None => return Err(self.the_refusal_of_an_empty_parenthesis(&empty.unwrap())),
        };
        if let Some(error) = waiting {
            return Err(error);
        }
        Ok(Node::Switch {
            subject,
            cases,
            case_sense,
            line: token.line,
        })
    }

    /// Whether the brace that closes the block is there.
    ///
    /// The switch of v2 looks for it before it reads the cases, and a
    /// switch that is not closed says so.
    pub(super) fn the_closing_brace_is_there(&self) -> bool {
        for token in self.tokens.iter().skip(self.position) {
            if token.kind == TokenKind::Eof {
                return false;
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                return true;
            }
        }
        false
    }

    /// The body of a case.
    ///
    /// AutoHotkey writes it in braces, or after a colon, with the statements
    /// under it. Both are accepted here.
    pub(super) fn parse_case_body(&mut self) -> Result<Vec<Node>, SyntaxError> {
        if self.at_op(&["{"]) {
            // Measured on the binary of v2.0.19: the body of
            // a case is the statements under it, and a brace is not one:
            // "This line does not contain a recognized action."
            let token = self.peek().clone();
            return Err(self.error(format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )));
        }
        // Measured on the binary of v2.0.19: the case needs
        // the colon, and the line of the script says where it was.
        if !self.at_op(&[":"]) {
            let token = self.peek().clone();
            return Err(SyntaxError {
                message: format!(
                    "Missing \":\"\n     Specifically: {}",
                    the_source_of_the_line(self, token.line)
                ),
                line: token.line,
                column: token.column,
            });
        }
        self.position += 1;
        let mut body = Vec::new();
        self.skip_newlines();
        // Measured on the binary of v2.0.33: the body of a case may be a
        // block on the line after the colon -- `case X:` then `{ ... }`.
        // In v1, a `case`/`default` arm may contain multiple consecutive
        // `{ ... }` blocks (`default:\n{\n...\n}\n{\n...\n}`).
        if !self.dialect.is_the_v1() && self.at_op(&["{"]) {
            let line = self.peek().line;
            return self.parse_block("case", line);
        }
        loop {
            let token = self.peek().clone();
            if token.kind == TokenKind::Eof {
                // The brace that closes the switch is not there.
                return Err(SyntaxError {
                    message: "Missing \"}\"".into(),
                    line: token.line,
                    column: token.column,
                });
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                break;
            }
            // The label of the next case ends the body of this one: the
            // `case` is a word of the dialect and the `default` is a name,
            // and the name is the label when a colon comes after it.
            if token.kind == TokenKind::Keyword && token.value.eq_ignore_ascii_case("case") {
                break;
            }
            if token.kind == TokenKind::Name
                && token.value.eq_ignore_ascii_case("default")
                && self.a_colon_comes_after()
            {
                break;
            }
            // Measured on the binary of v2.0.19: the body of a case is the
            // statements under it, and a brace that opens a block on the
            // line of the case is not a recognized action.
            if !self.dialect.is_the_v1() && token.kind == TokenKind::Op && token.value == "{" {
                return Err(self.error(format!(
                    "This line does not contain a recognized action.\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, self.position)
                )));
            }
            body.extend(self.parse_statement()?);
            self.skip_newlines();
        }
        Ok(body)
    }

    pub(super) fn parse_return(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        // Measured on the binary of v1.1.37.02: the v1 writes the comma of
        // the command: the `Return, value` is the `Return value`.
        if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
            self.next();
        }
        // Measured on the binary of v2.0.19: a return that
        // carries a value outside a function is refused at the load, and the
        // reason comes before the one of the expression that it carries.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 reads the parameter of the return before it refuses the return,
        // and so the name that is not legal is the first refusal.
        if !self.dialect.the_parameter_of_the_return_is_read_first()
            && !self.at_end_of_statement()
            && !self.in_function
        {
            return Err(SyntaxError {
                message: "Return's parameter should be blank except inside a function.".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        let value = if self.at_end_of_statement() {
            None
        } else {
            let started_with_unspaced_percent = self.dialect.is_the_v1()
                && self.at_op(&["%"])
                && self
                    .tokens
                    .get(self.position + 1)
                    .is_some_and(|next| !next.spaced);
            let expr = self.the_expression_of_a_statement()?;
            if !self.dialect.is_the_v1()
                && !self.dialect.policy().parser.the_chain_may_be_skipped
                && (matches!(expr, Node::Unset { .. }) || the_node_is_the_unset_keyword(&expr))
            {
                return Err(SyntaxError {
                    message: "Syntax error.".to_string(),
                    line: token.line,
                    column: token.column,
                });
            }
            Some(Box::new(Self::unwrap_v1_return_single_deref(
                expr,
                started_with_unspaced_percent,
            )))
        };
        if self.dialect.the_parameter_of_the_return_is_read_first()
            && value.is_some()
            && !self.in_function
        {
            return Err(SyntaxError {
                message: "Return's parameter should be blank except inside a function.".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of v1.1.37.02: the comma after the value
        // of the return opens the list of the v1: the `return 0, g()` reads
        // the zero, runs the g(), and answers the zero. In v2/v2.1, Return
        // accepts at most 1 parameter.
        let tail = if value.is_some() {
            if self.dialect.is_the_v1() {
                self.the_legacy_list()?
            } else if self.at_op(&[","]) {
                return Err(self.error("\"Return\" accepts at most 1 parameter.".to_string()));
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        self.end_of_statement()?;
        Ok(Node::Return {
            value,
            tail,
            line: token.line,
            fat_arrow: false,
        })
    }

    /// Measured on v1.1.37.02: `Return %var%` (when the entire return value is a
    /// bare `%var%`) returns the value of `var` directly (single deref, matching
    /// `Return var`), whereas `Return (%var%)`, `Return % %var%`, or
    /// `Return %var% . ""` performs a double dereference.
    pub(super) fn unwrap_v1_return_single_deref(node: Node, started_with_unspaced_percent: bool) -> Node {
        if !started_with_unspaced_percent {
            return node;
        }
        match node {
            Node::DynamicName { mut pieces, line } => {
                let is_single_var = pieces.len() == 1
                    && matches!(
                        pieces.first(),
                        Some(DynamicPiece::Value(inner))
                            if matches!(inner.as_ref(), Node::Var { .. })
                    );
                if is_single_var
                    && let Some(DynamicPiece::Value(inner)) = pieces.pop()
                {
                    *inner
                } else {
                    Node::DynamicName { pieces, line }
                }
            }
            other => other,
        }
    }

    pub(super) fn parse_exitapp(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        let code = if self.at_end_of_statement() {
            None
        } else {
            Some(Box::new(self.the_expression_of_a_statement()?))
        };
        self.end_of_statement()?;
        Ok(Node::ExitApp {
            code,
            line: token.line,
        })
    }

    /// `try { } catch { } else { } finally { }`.
    pub(super) fn parse_try(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        // The v1 writes the comma of the command: the `Try, Run url`.
        if self.dialect.is_the_v1() && self.at_op(&[","]) {
            self.next();
        }
        // Measured on the binary of v2.0.19: the try takes no
        // parenthesis, and the dialect names the statement that carries it.
        self.the_construct_takes_no_parenthesis(token.line)?;
        self.end_of_block()?;
        let body = self.parse_block("Try", token.line)?;
        let mut catches = Vec::new();
        loop {
            self.skip_newlines();
            if !self.at_keyword(&["catch"]) {
                break;
            }
            catches.push(self.parse_catch()?);
        }
        let mut otherwise = Vec::new();
        self.skip_newlines();
        // The v1 has no `else` of a try: the `Else` that comes after a
        // `Try` belongs to the `If` that holds it.
        if !self.dialect.is_the_v1() && self.at_keyword(&["else"]) {
            let keyword = self.next();
            self.the_construct_takes_no_parenthesis(keyword.line)?;
            // Measured on the binary of v2.0.19: the else of a
            // try needs a catch before it, and it names itself when there is
            // none. The parenthesis that it carries is refused before that.
            if catches.is_empty() {
                return Err(SyntaxError {
                    message: "Unexpected \"Else\"".to_string(),
                    line: keyword.line,
                    column: keyword.column,
                });
            }
            self.end_of_block()?;
            otherwise = self.parse_block("Else", keyword.line)?;
        }
        let mut finally = Vec::new();
        self.skip_newlines();
        if self.at_keyword(&["finally"]) {
            let keyword = self.next();
            self.the_construct_takes_no_parenthesis(keyword.line)?;
            self.end_of_block()?;
            finally = self.parse_block("Finally", keyword.line)?;
            validate_no_jumps_exiting_finally(&finally)?;
        }
        Ok(Node::Try(Box::new(TryNode {
            body,
            catches,
            otherwise,
            finally,
            line: token.line,
        })))
    }

    /// `catch { }`, `catch as e { }`, `catch Error { }`, `catch Error as e { }`.
    ///
    /// The class is a name and not an expression: the prototype of the
    /// class is resolved when the script is read.
    pub(super) fn parse_catch(&mut self) -> Result<Catch, SyntaxError> {
        let token = self.next();
        // The catch of the v1 takes everything that is thrown; the v2
        // takes the errors alone when no class is named.
        let mut class = if self.dialect.is_the_v1() {
            "any".to_string()
        } else {
            "error".to_string()
        };
        let mut variable = None;
        // The classes after the first one: `catch A, B` takes both.
        let mut also: Vec<String> = Vec::new();
        // Measured on the binary of v1.1.37.02: the v1 writes the variable
        // after a comma: the `Catch, err` takes the next statement as its
        // body, and the variable holds the exception.
        if self.dialect.is_the_v1() && self.at_op(&[","]) {
            self.next();
            if self.peek().kind == TokenKind::Name
                && (!self.at_the_word("in")
                    || self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|t| t.value.eq_ignore_ascii_case("in")))
            {
                variable = Some(self.parse_catch_variable(false)?);
            }
            self.end_of_block()?;
            let body = self.parse_block("Catch", token.line)?;
            return Ok(Catch {
                // The catch of the v1 takes everything that is thrown.
                class: "any".to_string(),
                also: Vec::new(),
                variable,
                body,
            });
        }
        // The list of the parameters may be between parentheses.
        let mut in_parentheses = false;
        if self.at_op(&["("]) {
            self.next();
            in_parentheses = true;
        }
        if self.at_keyword(&["as"]) {
            self.next();
            variable = Some(self.parse_catch_variable(true)?);
        } else if self.peek().kind == TokenKind::Name {
            let name = self.next();
            if self.dialect.is_the_v1() {
                // The catch of the v1 has no class: the name that follows
                // it is the variable that holds the exception.
                //
                // Measured on the binary of the v1.1.37.02:
                // the `catch e` of the v1 catches the error that was
                // thrown, and the `e` holds it.
                variable = Some(name.value);
            } else {
                let mut class_name = name.value;
                while self.at_op(&["."])
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|t| matches!(t.kind, TokenKind::Name | TokenKind::Keyword))
                {
                    self.next();
                    let seg = self.next();
                    class_name.push('.');
                    class_name.push_str(&seg.value);
                }
                class = class_name.clone();
                if self.at_keyword(&["as"]) {
                    self.next();
                    variable = Some(self.parse_catch_variable(false)?);
                }
                let specifically = match &variable {
                    Some(var) => format!("{class_name} as {var}"),
                    None => class_name.clone(),
                };
                if let Some(scope) = self.catch_classes.last_mut() {
                    scope.push(CatchClassRef {
                        name: class_name,
                        specifically,
                        line: name.line,
                        column: name.column,
                    });
                }
                // Measured on the binary of v2.1-alpha.39: a catch may name
                // more than one class -- the `catch TargetError, IndexError`
                // takes the values of both -- and the variable that holds the
                // value follows the last one.
                while variable.is_none() && self.at_op(&[","]) {
                    self.next();
                    if self.peek().kind != TokenKind::Name {
                        break;
                    }
                    let more = self.next();
                    let mut more_name = more.value;
                    while self.at_op(&["."])
                        && self
                            .tokens
                            .get(self.position + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Name | TokenKind::Keyword))
                    {
                        self.next();
                        let seg = self.next();
                        more_name.push('.');
                        more_name.push_str(&seg.value);
                    }
                    also.push(more_name.clone());
                    if self.at_keyword(&["as"]) {
                        self.next();
                        variable = Some(self.parse_catch_variable(false)?);
                    }
                    let specifically = match &variable {
                        Some(var) => format!("{more_name} as {var}"),
                        None => more_name.clone(),
                    };
                    if let Some(scope) = self.catch_classes.last_mut() {
                        scope.push(CatchClassRef {
                            name: more_name,
                            specifically,
                            line: more.line,
                            column: more.column,
                        });
                    }
                }
            }
        }
        if in_parentheses {
            self.expect_op(")")?;
        }
        self.end_of_block()?;
        let body = self.parse_block("Catch", token.line)?;
        let _ = token;
        Ok(Catch {
            class,
            also,
            variable,
            body,
        })
    }

    /// The name of the variable that holds the value that was caught.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the `catch as Error`
    /// names the class that is caught as the output variable of the
    /// statement, and the name of a class may not be the output variable
    /// of an assignment.
    pub(super) fn parse_catch_variable(&mut self, the_output_variable: bool) -> Result<String, SyntaxError> {
        let token = self.next();
        if token.kind != TokenKind::Name {
            return Err(SyntaxError {
                message: "the variable of a catch needs a name".into(),
                line: token.line,
                column: token.column,
            });
        }
        if !self.dialect.is_the_v1() && token.value.eq_ignore_ascii_case("isset") {
            return Err(SyntaxError {
                message: format!(
                    "The following reserved word must not be used as a variable name:\n{:?}",
                    token.value
                ),
                line: token.line,
                column: token.column,
            });
        }
        if !self.dialect.is_the_v1() {
            self.the_assignment_is_recorded(
                &token.value,
                AssignOp::Set,
                token.line,
                token.column,
                the_output_variable,
            );
        }
        Ok(token.value)
    }

    /// The operator that a declaration may carry.
    ///
    /// Measured on the binary of v2.0.19: the declaration
    /// carries any operator of the write -- `global n += 1` adds the one to the
    /// value that is there -- and the increment and the null assignment of the
    /// v2.1 are not among them.
    pub(super) fn the_operator_of_a_declaration(&self) -> Option<String> {
        let token = self.tokens.get(self.position)?;
        if token.kind != TokenKind::Op {
            return None;
        }
        match token.value.as_str() {
            ":=" | "+=" | "-=" | "*=" | "/=" | "//=" | ".=" | "&=" | "|=" | "^=" | "<<="
            | ">>=" | ">>>=" => Some(token.value.clone()),
            // Measured on the binary of v1.1.37.02: the v1 writes with the
            // equal sign, and a declaration of it carries it: the
            // `static var = 1` is a declaration with the value one.
            "=" if self.dialect.the_declaration_may_carry_the_equal_sign() => {
                Some(token.value.clone())
            }
            _ => None,
        }
    }

    /// `global name` or `local name`: a declaration of v2.
    ///
    /// The names are read when the script is read, and the values wait for
    /// the statement that carries them.
    pub(super) fn parse_declaration(&mut self, kind: DeclareKind) -> Result<Node, SyntaxError> {
        let token = self.next();
        // The place where the declaration begins: the word that opens it.
        // The text that the refusal of it names is the source of the
        // declaration, and it begins here.
        let start = (token.line, token.column);
        let mut names = Vec::new();
        while !self.at_end_of_statement() {
            // In v1, redundant/combined modifiers such as `Global Global x`,
            // `global static x`, or `Local this, local that` skip the modifier
            // when another variable name immediately follows (while `local Global, x`
            // keeps `Global` as the variable name because `,` follows it).
            if self.dialect.is_the_v1()
                && self.peek().kind == TokenKind::Keyword
                && matches!(
                    self.peek().value.to_lowercase().as_str(),
                    "global" | "local" | "static"
                )
                && self.tokens.get(self.position + 1).is_some_and(|next| {
                    next.kind == TokenKind::Name
                        || (next.kind == TokenKind::Keyword
                            && self.dialect.the_words_may_be_the_name_of_a_variable())
                })
            {
                self.next();
                continue;
            }
            if self.dialect.is_the_v1() && self.at_op(&[","]) {
                self.next();
                continue;
            }
            let name = self.next();
            let name_at = self.position - 1;
            if name.kind != TokenKind::Name
                && !(self.dialect.the_numbers_may_be_names() && name.kind == TokenKind::Number)
                && !((self.dialect.the_words_may_be_the_name_of_a_variable()
                    || (!self.dialect.is_the_v1()
                        && matches!(
                            crate::lexer::the_refusal_of_a_word(&name.value),
                            Some(TheRefusal::Class | TheRefusal::Func)
                        )))
                    && name.kind == TokenKind::Keyword)
            {
                return Err(self.error(format!("a declaration needs a name, not {:?}", name.value)));
            }
            // Measured on the binary of v1.1.37.02: the name of a variable of
            // the v1 may not be longer than 253 characters, and the
            // declaration that names one of 254 is refused with "Variable name
            // too long." and the name -- the `local <254>`, the `global <254>`
            // and the `static <254>`.
            if self.dialect.is_the_v1()
                && let Some(refusal) = the_refusal_of_the_length_of_a_name(&name.value)
            {
                return Err(SyntaxError {
                    message: refusal,
                    line: name.line,
                    column: name.column,
                });
            }
            if !self.dialect.is_the_v1() && name.value.eq_ignore_ascii_case("isset") {
                return Err(SyntaxError {
                    message: format!(
                        "The following reserved word must not be used as a variable name:\n{:?}",
                        name.value
                    ),
                    line: name.line,
                    column: name.column,
                });
            }
            // A declaration may not name a parameter of the function: v2
            // says so.
            if self
                .parameters
                .last()
                .map(|parameters| {
                    parameters
                        .iter()
                        .any(|parameter| parameter.eq_ignore_ascii_case(&name.value))
                })
                .unwrap_or(false)
            {
                return Err(self.error(format!(
                    "This {} variable declaration conflicts with an existing parameter.\n     Specifically: {}",
                    kind.word(),
                    name.value
                )));
            }
            // Measured on the binary of v2.0.19: a static
            // declaration may not carry the name of a built-in variable,
            // and the declaration says that it conflicts with it. The
            // global may carry it: it names the built-in variable of the
            // dialect and not a variable of the script.
            if kind != DeclareKind::Global && crate::variables::is_built_in(&name.value) {
                return Err(self.error(format!(
                    "This {} variable declaration conflicts with an existing built-in variable.\n     Specifically: {}",
                    kind.word(),
                    name.value
                )));
            }
            // Measured on the binary of v1.1.37.02: the v1
            // refuses the `global` of a built-in variable at the load, and
            // the name of it is in the refusal.
            if kind == DeclareKind::Global
                && let Some(message) = self
                    .dialect
                    .the_refusal_of_a_global_of_a_built_in_variable(&name.value)
                {
                    return Err(self.error(message));
                }
            // Measured on the binary of v2.0.19: what a
            // declaration may carry after the name is an operator of the write
            // and nothing else -- `global n++` is an "Invalid variable
            // declaration.", and so are `global n 1` and `global n ? 1` -- and
            // the refusal names the name and the rest of the line.
            //
            // Measured on the binary of v2.0.19: the null
            // assignment of the v2.1 is not an operator of the v2.0.19 --
            // `global n ??= 1` is an "Invalid variable declaration." there --
            // and the v2.1 carries it.
            if self.dialect.policy().parser.a_comma_separates_statements
                && !self.at_end_of_statement()
                && !self.at_op(&[","])
                && self.the_operator_of_a_declaration().is_none()
            {
                return Err(self.error(format!(
                    "Invalid variable declaration.\n     Specifically: {}",
                    the_source_of_the_rest_of_the_line(self, name_at)
                )));
            }
            // The value of the declaration: `global g := 1`.
            //
            // Measured on the binary of v2.0.19: the declaration
            // may carry any operator of the write -- `global n += 1` adds the
            // one to the value that is there -- and the null assignment of the
            // v2.1 is not among them: `global n ??= 1` is an "Invalid variable
            // declaration." too.
            let mut text = name.value.clone();
            let mut op = AssignOp::Set;
            if self.dialect.is_the_v1()
                && self.the_operator_of_a_declaration().is_none()
                && self.peek().kind == TokenKind::Newline
            {
                let saved_pos = self.position;
                self.skip_newlines();
                if self.the_operator_of_a_declaration().is_none() {
                    self.position = saved_pos;
                }
            }
            let value = if let Some(operator) = self.the_operator_of_a_declaration() {
                op = the_assignment_operator(&operator).unwrap_or(AssignOp::Set);
                self.next();
                let start = self.position;
                let value = self.the_expression_of_a_statement()?;
                // Measured on the binary of v2.1-alpha.39: the operand on the
                // right of a compound assignment may not be the keyword
                // `unset`; the `:=` and the `??=` take it.
                if self.dialect.policy().runtime.an_operator_refuses_the_unset_operand
                    && !matches!(op, AssignOp::Set | AssignOp::CoalesceSet)
                    && the_node_is_the_unset_keyword(&value)
                {
                    return Err(SyntaxError {
                        message: "This operator's right operand must not be unset.".to_string(),
                        line: name.line,
                        column: name.column,
                    });
                }
                text.push(' ');
                text.push_str(&operator);
                text.push(' ');
                text.push_str(&the_text_of_the_tokens(self, start, self.position));
                Some(Box::new(value))
            } else {
                None
            };
            names.push(Declared {
                name: name.value,
                value,
                op,
                text,
            });
            if !self.at_op(&[","]) {
                // Measured on the binary of v1.1.37.02: the line that begins
                // with a comma continues the declaration, and the blank
                // lines and the comments between the two do not break it:
                // the `Static x` and `, y := 1` below are one declaration.
                //
                // The comma is the first thing of the line that comes, and
                // the declaration goes on with the name that follows it:
                // the `Global a := 1` of a script of the v1 and the
                // `, b := 2` that comes on the next line are one
                // declaration of two names, and the `Static Dummy` of the
                // font library and the `, FR_PRIVATE := 0x10` that comes
                // on the next line are one declaration of two names.
                if self.peek().kind == TokenKind::Newline
                    && self.the_next_line_begins_with_a_comma()
                {
                    self.skip_newlines();
                    self.next();
                    // The name that comes after the comma is the next name
                    // of the declaration.
                    continue;
                }
                break;
            }
            if !self.at_op(&[","]) {
                break;
            }
            self.next();
            if self.dialect.a_line_that_ends_with_an_operator_continues() {
                self.skip_newlines();
            }
        }
        // The place where the declaration ends: the end of the last name
        // of it. The text that the refusal of it names is the source of
        // the declaration, and it ends here.
        let end = self.the_end_of_the_tokens(self.position);
        // The `global` alone is the mode of a function, and the `local`
        // alone is a declaration of no name.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the `global` alone at the top level of the script, and
        // the line holds no action.
        //
        // The v2 accepts it at the top level of the script.
        if kind == DeclareKind::Global
            && names.is_empty()
            && self.parameters.is_empty()
            && (!self.dialect.the_bare_global_is_the_mode_of_the_script()
                || (!self.in_function
                    && !self.the_body_of_a_hotkey_is_a_scope()
                    && self.blocks > 0))
        {
            return Err(self.the_error_of_the_refused_declaration(start, end));
        }
        // A bare `local` is never a thing: only `global` has a mode, and
        // the bare `static` is a declaration with no name.
        //
        // Measured on the binary of v2.0.19: the bare
        // `static` inside a function is accepted, and the bare `local` is
        // refused.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 accepts the `local` alone inside a function, and it refuses it
        // at the top level of the script, where the line holds no action.
        let the_bare_local_is_accepted = self.dialect.the_bare_local_is_a_declaration_of_no_name()
            && !self.parameters.is_empty();
        if kind == DeclareKind::Local && names.is_empty() && !the_bare_local_is_accepted {
            return Err(self.the_error_of_the_refused_declaration(start, end));
        }
        // A `local` outside a function has no scope to live in, and a
        // `static` has no function to live in.
        //
        // Measured on the binary of v2.0.19: the `static` at
        // the top level is refused, and the text that is named is the whole
        // declaration.
        //
        // Measured on the binary of the v2.0.33: the body of a hotkey is the
        // body of a function, and the `static` and the `local` of it are
        // declarations in it: the `F3:: { static lastActivated := "" }` is a
        // script that loads.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 refuses the same declarations, and it says that the line holds
        // no action.
        if (kind == DeclareKind::Local || kind == DeclareKind::Static)
            && self.parameters.is_empty()
            && !self.the_body_of_a_hotkey_is_a_scope()
        {
            return Err(self.the_error_of_the_refused_declaration(start, end));
        }
        self.end_of_statement()?;
        Ok(Node::Declare {
            scope: kind,
            names,
            line: token.line,
        })
    }

    /// The error of a declaration that the dialect refuses.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// says that the line holds no action, and it names the declaration:
    /// the "global", the "local", the "local x" and the "local x := 1".
    ///
    /// The v2 says "Unexpected declaration." and names the same text.
    pub(super) fn the_error_of_the_refused_declaration(
        &self,
        start: (u32, u32),
        end: (u32, u32),
    ) -> SyntaxError {
        let text = self.the_source_of_a_declaration(start, end);
        self.error(self.dialect.the_message_of_the_refused_declaration(&text))
    }

    /// The text of a declaration that the dialect refuses: the source of
    /// it, the way the script wrote it.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `static
    /// MODULEID := 230909, oldNotify="*"` is refused with the line as it
    /// was written, the comma and the spaces of it. The text of the
    /// tokens is not that text: the comma is not a token of the name and
    /// the spaces of the script are not the spaces that the tokens carry.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the declaration
    /// that goes on to the line that comes is named without the newline
    /// in it -- the "Static x" and the ", y := 1" are the "Static x, y
    /// := 1".
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the newline of it is
    /// a space in the v2 -- the "static x" and the ", y := 1" are the
    /// "static x , y := 1".
    pub(super) fn the_source_of_a_declaration(&self, start: (u32, u32), end: (u32, u32)) -> String {
        self.the_source_between(start, end)
            .replace('\n', self.dialect.the_newline_of_a_declaration_becomes())
    }

    /// The label of a line, when the line is one.
    ///
    /// Measured on the binary of v2.0.19: a label is a name
    /// and a colon, and nothing else may be written on the line of it. The
    /// name is of letters, of digits and of the underscore, and it may
    /// begin with a digit: `1abc:` is a label. A line that ends with a
    /// colon and is not one of them is a line that holds no action.
    pub(super) fn parse_label(&mut self) -> Result<Option<Node>, SyntaxError> {
        let (tok_line, is_valid_start) = {
            let token = self.peek();
            let valid = self.dialect.policy().parser.the_name_of_a_label_may_carry_any_character
                || token.kind == TokenKind::Name
                || token.kind == TokenKind::Number
                || (token.kind == TokenKind::Keyword
                    && ![
                        "if", "while", "for", "loop", "switch", "try", "catch", "finally", "else",
                    ]
                    .iter()
                    .any(|kw| token.value.eq_ignore_ascii_case(kw)));
            (token.line, valid)
        };
        // The name of a label of the v1 is the text that comes before the
        // colon, and it may begin with any character: the `return:` and the
        // `^a:` are labels that the official loads.
        if !is_valid_start {
            return Ok(None);
        }
        // The tokens of the line, up to the end of it.
        let mut end = self.position;
        while end < self.tokens.len() {
            let next = &self.tokens[end];
            if next.kind == TokenKind::Newline || next.kind == TokenKind::Eof {
                break;
            }
            if next.kind == TokenKind::Op && next.value == "}" {
                break;
            }
            end += 1;
        }
        let line = &self.tokens[self.position..end];
        let Some(colon) = line.last() else {
            return Ok(None);
        };
        if colon.kind != TokenKind::Op || colon.value != ":" {
            // The line may hold a label with something else written after
            // it: `done: FileAppend "x", "*"` holds no action.
            let writes_more = match line.get(1) {
                Some(second) => {
                    second.kind == TokenKind::Op && second.value == ":" && !second.spaced
                }
                None => false,
            };
            if !writes_more {
                return Ok(None);
            }
            return Err(self.the_line_holds_no_action(tok_line));
        }
        // The name of the label: the tokens before the colon.
        let name = the_name_of_a_label(
            &line[..line.len() - 1],
            self.dialect.policy().parser.the_name_of_a_label_may_carry_any_character,
        );
        match name {
            Some(name) => {
                // Measured on the binary of AutoHotkey v1.1.37.02 on
                // 2026-11-27: the name of a label of the v1 is the text that
                // comes before the colon, and it may not carry an escape: the
                // `a`b:` is refused with "This line does not contain a
                // recognized action." and the text of the name, and the
                // `a"b:` is a label that the official loads.
                if self.dialect.policy().parser.the_name_of_a_label_may_carry_any_character
                    && self.the_name_of_the_label_carries_an_escape(tok_line, colon)
                {
                    return Err(self.the_label_holds_no_action(tok_line, colon));
                }
                // The space before the colon is not allowed: `done :` is
                // not a label.
                if colon.spaced {
                    return Err(self.the_line_holds_no_action(tok_line));
                }
                self.position = end;
                // Measured on the binary of v1.1.37.02: the
                // label that a command names may be written anywhere in the
                // script, and the name of a label does not know its case.
                self.label_names.insert(name.to_lowercase());
                // The label may name a loop, and the break that names it
                // counts the loops between the two. Only a label that is
                // followed by a loop names one: measured on the binary of
                // v2.0.19, a label before anything else is
                // "Parameter #1 invalid." when a break names it.
                let names_a_loop = self.a_loop_follows_the_label();
                self.label_loops
                    .push((name.to_lowercase(), self.loops, names_a_loop));
                Ok(Some(Node::Label {
                    name,
                    line: tok_line,
                }))
            }
            None => {
                // A v1 command line with comma-separated parameters whose last
                // literal argument happens to be `:` (`StringSplit, v, Field, :`)
                // is a legacy command call, never a label.
                if self.dialect.policy().parser.legacy_commands
                    && line[..line.len() - 1]
                        .iter()
                        .any(|t| t.kind == TokenKind::Op && t.value == ",")
                {
                    return Ok(None);
                }
                // A name with a dash or with a dot is not a label, and the
                // line that holds it holds no action. A name with a space
                // is an expression that the parser reads the way it reads
                // every other one.
                if line[..line.len() - 1]
                    .iter()
                    .skip(1)
                    .any(|token| token.spaced)
                {
                    return Ok(None);
                }
                Err(self.the_line_holds_no_action(tok_line))
            }
        }
    }

    /// `Goto name`: the jump to a label.
    ///
    /// Measured on the binary of v2.0.19: the parameter of a
    /// `Goto` is not an expression. It is the name of a label, and it is
    /// read as the text of it: `Goto "done"` looks for a label that is
    /// called `"done"`, with the quotes, and `Goto done` looks for the
    /// label `done`. The name of a label does not know its case.
    ///
    /// The `Goto` needs one parameter and it takes one: the load refuses
    /// the one that has none, and the load refuses the one that has more.
    pub(super) fn parse_goto(&mut self) -> Result<Node, SyntaxError> {
        let keyword_at = self.position;
        let token = self.next();
        // The v1 writes the comma of the command: the `Goto, done` is
        // the `Goto done`.
        if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
            self.next();
        }
        // Measured on the binary of v2.0.19: the parenthesis
        // that is spaced is a part of the text of the name of the label --
        // `Goto (done)` looks for the label "(done)". The parenthesis that
        // is not spaced is the parenthesis of the dialect.
        let parenthesised = self.at_op(&["("]) && !self.peek().spaced;
        let open_at = self.position;
        if parenthesised {
            self.next();
        }
        // Measured on the binary of v2.0.19: the parenthesis
        // that is not spaced holds the expression whose value is the name of
        // the label, and the jump is resolved when it runs. The jump takes one
        // parameter, and a second one is `"Goto" accepts at most 1 parameter.`
        // with the text of the line from the word.
        if parenthesised && !self.dialect.policy().parser.legacy_commands {
            self.the_expression_begins();
            // Measured on the binary of v2.0.33: the parenthesis that holds
            // nothing is the parameter that is not there -- `Goto()` is
            // '"Goto" requires at least 1 parameter.' naming `Goto(`.
            if self.at_op(&[")"]) {
                let text = the_source_of_the_tokens(self, keyword_at, open_at + 1);
                return Err(self.error(format!(
                    "\"{}\" requires at least 1 parameter.\n     Specifically: {text}",
                    self.dialect
                        .the_name_of_the_word_that_wants_a_parameter("goto")
                )));
            }
            let value = self.parse_expression()?;
            self.skip_newlines();
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                let mut end = self.position;
                while end < self.tokens.len()
                    && self.tokens[end].kind != TokenKind::Newline
                    && self.tokens[end].kind != TokenKind::Eof
                    && !(self.tokens[end].kind == TokenKind::Op && self.tokens[end].value == ")")
                {
                    end += 1;
                }
                return Err(self.error(format!(
                    "\"Goto\" accepts at most 1 parameter.\n     Specifically: {}",
                    the_source_of_the_tokens(self, keyword_at, end)
                )));
            }
            self.expect_op(")")?;
            self.end_of_statement()?;
            return Ok(Node::GotoComputed {
                value: Box::new(value),
                line: token.line,
            });
        }
        let start = self.position;
        let mut end = start;
        let mut parameters = 1;
        while end < self.tokens.len() {
            let next = &self.tokens[end];
            if next.kind == TokenKind::Newline || next.kind == TokenKind::Eof {
                break;
            }
            if parenthesised && next.kind == TokenKind::Op && next.value == ")" {
                break;
            }
            if !parenthesised && next.kind == TokenKind::Op && next.value == "}" {
                break;
            }
            // The comma is what makes a parameter of its own.
            if next.kind == TokenKind::Op && next.value == "," {
                parameters += 1;
            }
            end += 1;
        }
        // Measured on the binary of v2.0.19: the name of the
        // label is the text of the source, and the space that the script
        // wrote inside it is not one: `Goto (nonewhere)` looks for the
        // label "(nonewhere)".
        let name = the_source_of_the_tokens(self, start, end);
        self.position = end;
        if parenthesised && self.at_op(&[")"]) {
            self.next();
        }
        // The `Goto` needs a parameter.
        //
        // Measured on the binary of v2.0.19: the failure
        // names the text that the dialect had read when it refused it, and
        // the parenthesis is part of that text: `Goto()` names `Goto(`.
        if name.is_empty() {
            let text = if parenthesised {
                the_source_of_the_tokens(self, keyword_at, open_at + 1)
            } else {
                the_source_of_the_line(self, token.line)
            };
            return Err(self.error(format!(
                "\"{}\" requires at least 1 parameter.\n     Specifically: {text}",
                self.dialect
                    .the_name_of_the_word_that_wants_a_parameter("goto")
            )));
        }
        // The `Goto` takes one.
        if parameters > 1 {
            return Err(self.error(format!(
                "\"Goto\" accepts at most 1 parameter.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )));
        }
        self.end_of_statement()?;
        Ok(Node::Goto {
            name,
            line: token.line,
        })
    }

    /// The refusal of a label that is written twice in the same scope.
    ///
    /// Measured on the binary of v2.0.19: the load refuses
    /// the second label of a name, and it says which name it is: "Duplicate
    /// label.\n     Specifically: done". The name of a label does not know its
    /// case, and the scope of a label is the scope it is written in.
    pub(super) fn check_the_labels(&self, body: &[Node]) -> Result<(), SyntaxError> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (name, line) in the_labels_of_a_scope(body) {
            let key = name.to_lowercase();
            if !seen.insert(key) {
                return Err(SyntaxError {
                    message: format!("Duplicate label.\n     Specifically: {name}"),
                    line,
                    column: 1,
                });
            }
        }
        // Measured on the binary of v2.0.19: the load refuses
        // the goto whose label is not in the scope, and it names the label.
        // The name of a label does not know its case, and the scope of a
        // label is the scope it is written in: the label of a function is
        // not the label of the script.
        //
        // The v1 refuses the jump at the end of the load, and the complaint
        // of it is the one of the v1.
        if !self.dialect.the_goto_is_refused_with_the_labels() {
            return Ok(());
        }
        for (name, line) in the_gotos_of_a_scope(body) {
            if !seen.contains(&name.to_lowercase()) {
                return Err(SyntaxError {
                    message: format!(
                        "Label not found in current scope.\n     Specifically: {name}"
                    ),
                    line,
                    column: 1,
                });
            }
        }
        Ok(())
    }

    /// The failure of a line that holds no action.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// text that the refusal names is the text of the script, and not the
    /// name that the escape made: the `a`:b` is refused with the text
    /// "a`:b".
    pub(super) fn the_line_holds_no_action(&self, line: u32) -> SyntaxError {
        // Measured on the binary of v1.1.37.02: the rest of the line of a
        // brace that closes nothing is a statement of its own, and the text
        // that a refusal of it names is the rest of the line.
        let from_column = match self.the_rest_of_the_line {
            Some((the_line, column)) if the_line == line => column,
            _ => 1,
        };
        self.error(format!(
            "This line does not contain a recognized action.\n     Specifically: {}",
            self.the_text_of_the_line_as_the_script_wrote_it(line, from_column)
        ))
    }

    /// Whether the name of a label of the v1 carries an escape that the v1
    /// does not allow there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// name of a label of the v1 is the text that comes before the colon, and
    /// it may not carry the escape character: the `a`b:` is refused with "This
    /// line does not contain a recognized action." and the text of the name,
    /// and the `a"b:` is a label that the official loads.
    ///
    /// The escape of the comment flag is the one that may be there: the
    /// `a`;b:` is a label that the official loads, and the `a`b:` is not. The
    /// flag of the line is the one in force when the line is read: the
    /// `#CommentFlag @@` makes the `a`@b:` a label that is refused.
    pub(super) fn the_name_of_the_label_carries_an_escape(&self, line: u32, colon: &Token) -> bool {
        let Some(source) = self.lines.get(line.saturating_sub(1) as usize) else {
            return false;
        };
        let characters: Vec<char> = source.chars().collect();
        let end = (colon.column as usize)
            .saturating_sub(1)
            .min(characters.len());
        let escape = self.the_escape_char_of_the_line(line);
        let flag = self.the_comment_flag_of_the_line(line);
        // The flag of the line is one character, and the escape of it is the
        // one that the v1 allows in the name of a label.
        let flag = if flag.chars().count() == 1 {
            flag.chars().next()
        } else {
            None
        };
        let mut index = 0;
        while index < end {
            if characters[index] != escape {
                index += 1;
                continue;
            }
            let escaped = characters.get(index + 1).copied();
            if escaped != flag {
                return true;
            }
            index += 2;
        }
        false
    }

    /// The failure of the name of a label of the v1 that carries an escape.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    /// text that is named is the line of the label, the way the script wrote
    /// it: the `a`b:` is refused with the text "a`b:", and the escape of it
    /// is not expanded.
    pub(super) fn the_label_holds_no_action(&self, line: u32, colon: &Token) -> SyntaxError {
        let text = self
            .lines
            .get(line.saturating_sub(1) as usize)
            .map(|source| {
                let characters: Vec<char> = source.chars().collect();
                let end = (colon.column as usize).min(characters.len());
                characters[..end].iter().collect::<String>()
            })
            .unwrap_or_default();
        SyntaxError {
            message: format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                text.trim()
            ),
            line,
            column: 1,
        }
    }

    /// Whether the character that is illegal is glued to the name that opens
    /// the statement.
    ///
    /// Measured on the binary of v2.0.19: the hash and the
    /// semicolon that follow the name that opens the statement are a part of
    /// it, and the statement holds no action. Anywhere else they are illegal
    /// characters in an expression.
    pub(super) fn the_illegal_character_is_glued_to_the_name_that_opens(&self) -> bool {
        match self.tokens.get(self.position + 1) {
            Some(token) => the_token_is_an_illegal_character(self.dialect, token) && !token.spaced,
            None => false,
        }
    }

    /// Whether the statement begins with a member whose name is not a name.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the name
    /// of a member may not be a text, and the single quote is not a text in
    /// the v1: the `a.'b' := 5` and the `a."b" := 5` hold no action, and the
    /// whole line is named.
    ///
    /// The name that is a number is a name of the member: the `a.2` is the
    /// member "2" of the value of `a`.
    pub(super) fn the_statement_begins_with_a_member_whose_name_is_not_a_name(&self) -> bool {
        let Some(dot) = self.tokens.get(self.position + 1) else {
            return false;
        };
        if dot.kind != TokenKind::Op || dot.value != "." || dot.spaced {
            return false;
        }
        let Some(name) = self.tokens.get(self.position + 2) else {
            return false;
        };
        match name.kind {
            TokenKind::String | TokenKind::UnclosedText => true,
            TokenKind::Name => {
                self.dialect.the_single_quote_is_not_a_text() && name.value.starts_with('\'')
            }
            _ => false,
        }
    }

    /// The body of a loop.
    ///
    /// Measured on the binary of v2.0.19: the `break` and the
    /// `continue` need a loop around them, and the count of the loops that
    /// the parser is inside says whether there is one.
    pub(super) fn the_body_of_a_loop(&mut self, kind: &str, line: u32) -> Result<Vec<Node>, SyntaxError> {
        self.loops += 1;
        let body = self.parse_block(kind, line);
        self.loops -= 1;
        body
    }

    /// The failure of a `break` or a `continue` that has no loop around it.
    ///
    /// Measured on the binary of v2.0.19: the message is the
    /// one of the dialect, and it names no text. Measured: the
    /// number that follows the statement is the level of the loop that it
    /// leaves, and the level that is not one of the loops around it is
    /// refused with "Parameter #1 invalid." -- the zero and the number above
    /// the count of the loops are both of them. The parenthesis is not a
    /// level: the real binary reads it as a label, and that is left for the
    /// label work.
    pub(super) fn the_loop_of_the_break_or_the_continue(
        &self,
        line: u32,
        column: u32,
        level: u32,
    ) -> Result<(), SyntaxError> {
        if self.loops == 0 {
            return Err(SyntaxError {
                message: "Break/Continue must be enclosed by a Loop.".to_string(),
                line,
                column,
            });
        }
        if level == 0 || level as usize > self.loops {
            return Err(SyntaxError {
                message: "Parameter #1 invalid.".to_string(),
                line,
                column,
            });
        }
        Ok(())
    }

    /// The level of a `break` or of a `continue`: the integer that follows.
    ///
    /// Measured on the binary of v2.0.19: the level is an
    /// integer literal, and a statement without one is the level one. The
    /// token is only taken when it is one: a name, a parenthesis or an
    /// expression is not a level, and the rest of the statement is read the
    /// way it was.
    /// Whether the line after the label names a loop.
    ///
    /// Measured on the binary of v2.0.19: a label names the
    /// loop that follows it, and a label before anything else is not a loop
    /// at all.
    pub(super) fn a_loop_follows_the_label(&self) -> bool {
        let mut at = self.position;
        loop {
            while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
                at += 1;
            }
            let Some(token) = self.tokens.get(at) else {
                return false;
            };
            // Every label of a run of labels names the loop that follows the
            // run: measured on the binary of v2.0.19, two
            // labels one above the loop are both names of it.
            if (token.kind == TokenKind::Name || token.kind == TokenKind::Number)
                && self.tokens.get(at + 1).is_some_and(|colon| {
                    colon.kind == TokenKind::Op && colon.value == ":" && !colon.spaced
                })
            {
                at += 2;
                continue;
            }
            return token.kind == TokenKind::Keyword
                && matches!(
                    token.value.to_lowercase().as_str(),
                    "loop" | "while" | "for"
                );
        }
    }

    pub(super) fn the_level_of_the_break_or_the_continue(&mut self) -> Result<u32, SyntaxError> {
        if self.dialect.policy().parser.legacy_commands {
            // Measured on v1.1.37.02: `break 2` and `continue 2` take an
            // optional positive integer level (added in v1.1.29+), or a loop
            // label name (`Break, SearchLoop` / `break breakSwitch`).
            if self.peek().kind == TokenKind::Number
                && let Ok(n) = self.peek().value.parse::<u32>()
                && n >= 1
            {
                self.next();
                return Ok(n);
            }
            if self.peek().kind == TokenKind::Name {
                let written = self.peek().value.clone();
                self.next();
                let name = written.to_lowercase();
                if let Some((_, depth, names_a_loop)) = self
                    .label_loops
                    .iter()
                    .rev()
                    .find(|(label, _, _)| *label == name)
                    && *names_a_loop
                    && self.loops > *depth
                {
                    return Ok((self.loops - *depth) as u32);
                }
                return Ok(1);
            }
            return Ok(1);
        }
        let (the_kind, the_value, the_line, the_column) = {
            let token = self.peek();
            (token.kind, token.value.clone(), token.line, token.column)
        };
        if the_kind == TokenKind::Name {
            // Measured on the binary of v2.0.19: the break may
            // name a label that is written before a loop, and the level of the
            // break is the number of the loops between its own and the one
            // that the label names.
            let written = the_value;
            self.next();
            let name = written.to_lowercase();
            let found = self
                .label_loops
                .iter()
                .rev()
                .find(|(label, _, _)| *label == name)
                .map(|(_, depth, names_a_loop)| (*depth, *names_a_loop));
            let Some((depth, names_a_loop)) = found else {
                return Err(SyntaxError {
                    message: format!(
                        "Label not found in current scope.\n     Specifically: {written}"
                    ),
                    line: the_line,
                    column: the_column,
                });
            };
            if !names_a_loop {
                return Err(SyntaxError {
                    message: "Parameter #1 invalid.".to_string(),
                    line: the_line,
                    column: the_column,
                });
            }
            if self.loops == 0 {
                // The break is outside of every loop, and that failure is the
                // one of the break rather than the one of the label.
                return Ok(1);
            }
            if self.loops <= depth {
                return Err(SyntaxError {
                    message: "Parameter #1 invalid.".to_string(),
                    line: the_line,
                    column: the_column,
                });
            }
            return Ok((self.loops - depth) as u32);
        }
        if the_kind != TokenKind::Number {
            return Ok(1);
        }
        match the_value.parse::<u32>() {
            Ok(level) => {
                self.next();
                Ok(level)
            }
            Err(_) => Ok(1),
        }
    }
    /// The body of a block that is not the body of a loop.
    ///
    /// The body of a function is a scope of its own: the `break` and the
    /// `continue` of it do not belong to the loop that holds the function.
    pub(super) fn the_body_of_a_scope(
        &mut self,
        kind: &str,
        line: u32,
    ) -> Result<(Vec<Node>, u32), SyntaxError> {
        let loops = self.loops;
        let label_loops = self.label_loops.len();
        self.loops = 0; // The line of the brace that opens the body. Measured on the binary of
        // AutoHotkey v1.1.37.02: the v1 names this line when it
        // warns about a local that has the name of a global one, and the
        // brace may be on a line of its own.
        let body_line = self.the_line_of_the_brace_that_opens_the_body();
        let body = self.parse_block(kind, line);
        self.loops = loops;
        self.label_loops.truncate(label_loops);
        Ok((body?, body_line))
    }

    /// The line of the brace that opens the body of a scope.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the line of the brace when it warns about a local that has the
    /// name of a global one.
    pub(super) fn the_line_of_the_brace_that_opens_the_body(&self) -> u32 {
        let mut at = self.position;
        while let Some(token) = self.tokens.get(at) {
            if token.kind != TokenKind::Newline {
                return token.line;
            }
            at += 1;
        }
        self.peek().line
    }

    /// Whether the fat arrow of a definition comes next.
    ///
    /// Measured on the binary of v2.0.19: the arrow may be on
    /// the line of the parameters or on the one after it.
    pub(super) fn the_fat_arrow_comes_next(&mut self) -> bool {
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        let arrow = self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Op && token.value == "=>")
            .unwrap_or(false);
        if arrow {
            self.position = at;
        }
        arrow
    }

    /// The body of a definition that is written with the fat arrow.
    ///
    /// Measured on the binary of v2.0.19: the body of a
    /// definition may be an expression, and the fat arrow is what says so:
    /// `f(a) => a + 1` is a function that answers the expression of it. The
    /// definition that has no body says so, and the text that is named is
    /// the definition.
    pub(super) fn the_body_of_a_fat_arrow(
        &mut self,
        line: u32,
        inside_a_group: bool,
    ) -> Result<Vec<Node>, SyntaxError> {
        // The arrow of the definition.
        self.next();
        // The arrow may be on the line of the parameters or on the one after
        // it.
        self.skip_newlines();
        if self.peek().kind == TokenKind::Newline || self.peek().kind == TokenKind::Eof {
            return Err(SyntaxError {
                message: format!(
                    "Invalid function declaration.\n     Specifically: {}",
                    self.the_source_of_the_statement_of_the_line(line)
                ),
                line,
                column: self.peek().column,
            });
        }
        let value = self.the_expression_of_a_statement()?;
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
        // The body of a definition that is the value of a parenthesis ends
        // where the expression ends: the bracket that closes the group is
        // read by the group, and not by the body.
        if !inside_a_group {
            self.end_of_statement()?;
        }
        Ok(vec![Node::Return {
            value: Some(Box::new(value)),
            tail: Vec::new(),
            line,
            fat_arrow: true,
        }])
    }

    /// `throw value`, or `throw` alone.
    pub(super) fn parse_throw(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
            self.next();
        }
        let mut value = if self.at_end_of_statement() {
            None
        } else {
            Some(Box::new(self.the_expression_of_a_statement()?))
        };
        if self.dialect.is_the_v1()
            && let Some(first) = value.take()
        {
            let trailing = self.the_legacy_list()?;
            if trailing.is_empty() {
                value = Some(first);
            } else {
                let mut items = Vec::with_capacity(1 + trailing.len());
                items.push(*first);
                for node in trailing {
                    items.push(match node {
                        Node::Expression { value, .. } => *value,
                        other => other,
                    });
                }
                value = Some(Box::new(Node::Group {
                    items,
                    line: token.line,
                }));
            }
        }
        self.end_of_statement()?;
        Ok(Node::Throw {
            value,
            line: token.line,
        })
    }

    /// The `Until` of a `while`, when the dialect that carries the mechanisms
    /// of the v2.1 is the one that runs.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `flow-until.ahk`) and on the notes of v2.1-alpha: the word is the
    /// statement that comes right after the body of the loop, and the
    /// condition is read after every turn of it. The word that the script
    /// uses as the name of a variable is not the condition.
    pub(super) fn the_until_of_a_while(&mut self) -> Result<Option<Box<Node>>, SyntaxError> {
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        let Some(token) = self.tokens.get(at) else {
            return Ok(None);
        };
        if token.kind != TokenKind::Keyword || !token.value.eq_ignore_ascii_case("until") {
            return Ok(None);
        }
        let line = token.line;
        self.position = at;
        self.next();
        if self.at_end_of_statement() {
            return Err(self.error(format!(
                "\"Until\" requires at least 1 parameter.\n     Specifically: {}",
                the_source_of_the_line(self, line)
            )));
        }
        let condition = self.the_expression_of_a_statement()?;
        self.end_of_statement()?;
        Ok(Some(Box::new(condition)))
    }

    pub(super) fn parse_while(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // condition of the `while` of the v1 comes after a comma: `While, 1`.
        // The v2 has no comma there.
        if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
            self.next();
        }
        if self.at_end_of_statement() {
            // Measured on the binary of v2.0.19: the `while`
            // needs a condition, and it says so in its own words.
            return Err(self.error(format!(
                "\"{}\" requires at least 1 parameter.\n     Specifically: {}",
                self.dialect
                    .the_name_of_the_word_that_wants_a_parameter("while"),
                the_source_of_the_line(self, token.line)
            )));
        }
        // Measured on the binary of v2.0.19: the v2 reads the
        // body of the construct before it reads the condition, and the
        // refusal of a condition that is empty comes after the one of the
        // body.
        let empty = self.the_parenthesis_of_a_condition_is_empty();
        let condition = if empty.is_some() {
            self.next();
            self.next();
            None
        } else {
            let was_header = self.in_block_header;
            self.in_block_header = true;
            let condition = self.the_expression_of_a_statement().map(|mut cond| {
                if self.dialect.is_the_v1() {
                    let line = cond.line();
                    let mut items = vec![cond];
                    while self.at_op(&[","])
                        || (self.peek().kind == TokenKind::Newline
                            && self.the_next_line_begins_with_a_comma())
                    {
                        if self.peek().kind == TokenKind::Newline {
                            self.skip_newlines();
                        }
                        if self.at_op(&[","]) {
                            self.next();
                        }
                        if self.at_op(&["{"]) || self.at_end_of_statement() {
                            break;
                        }
                        match self.the_expression_of_a_statement() {
                            Ok(next_expr) => items.push(next_expr),
                            Err(_) => break,
                        }
                    }
                    cond = if items.len() == 1 {
                        items.pop().unwrap()
                    } else {
                        Node::Group { items, line }
                    };
                }
                cond
            });
            self.in_block_header = was_header;
            Some(self.the_condition_that_is_not_reported(token.line, "While", condition)?)
        };
        self.end_of_block()?;
        let body = self.the_body_of_a_loop("While", token.line)?;
        // Measured on the test suite of KeySharp (the corpus script
        // `flow-until.ahk`) and on the notes of v2.1-alpha: the `Until` of a
        // `while` comes after the body, and the v2.0.19 refuses the word. The
        // dialect that carries the mechanisms of the v2.1 takes it.
        let until = if self.dialect.policy().parser.a_while_may_carry_an_until {
            self.the_until_of_a_while()?
        } else {
            None
        };
        let otherwise = self.the_else_of_a_loop()?;
        let Some(condition) = condition else {
            return Err(self.the_refusal_of_an_empty_parenthesis(&empty.unwrap()));
        };
        Ok(Node::While(Box::new(WhileNode {
            condition: Box::new(condition),
            body,
            until,
            otherwise,
            line: token.line,
        })))
    }

    /// The `Else` of a loop, when the script writes one.
    ///
    /// Measured on the binary of v2.0.19: every loop of the v2
    /// -- the counted one, the one without a count, `Parse`, `Files`, `Read`,
    /// `while` and `for` -- may carry an `else`, and it runs exactly when the
    /// loop took no turn. The word may be on the line of the closing brace of
    /// the body or on the one that comes after it.
    pub(super) fn the_else_of_a_loop(&mut self) -> Result<Option<Vec<Node>>, SyntaxError> {
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
        {
            at += 1;
        }
        let Some(token) = self.tokens.get(at).cloned() else {
            return Ok(None);
        };
        if token.kind != TokenKind::Keyword || !token.value.eq_ignore_ascii_case("else") {
            return Ok(None);
        }
        self.position = at;
        self.next();
        if self.dialect.is_the_v1() {
            let body = self.the_body_of_the_else_of_the_v1(token.line)?;
            return Ok(Some(body));
        }
        self.end_of_block()?;
        let body = self.the_body_of_a_loop("Else", token.line)?;
        Ok(Some(body))
    }

}

/// The two bounds of the `between` of the legacy `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// is cut at the word `and`, and the word is the word of the dialect and
/// not the case of the script. The bounds are the texts that come around
/// it, and the spaces around them are not a part of them.
fn the_bounds_of_a_between(text: &str) -> Option<(String, String)> {
let chars: Vec<char> = text.chars().collect();
let mut at = 0;
while at < chars.len() {
    let start = at;
    while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
        at += 1;
    }
    if at > start {
        let word: String = chars[start..at].iter().collect();
        if word.eq_ignore_ascii_case("and") {
            let low: String = chars[..start].iter().collect();
            let high: String = chars[at..].iter().collect();
            return Some((low.trim().to_string(), high.trim().to_string()));
        }
    }
    if at == start {
        at += 1;
    }
}
None
}

/// The items of the list of the `in` and of the `contains` of the legacy
/// `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the list
/// is cut at the commas, and the spaces around them are a part of the item:
/// the `if x in a, b` asks whether the value of `x` is "a" or " b". Two
/// commas in a row are one comma in the item, and the item goes on: the
/// `if x in a,,b` asks whether the value of `x` is "a,b".
fn the_items_of_a_list(text: &str) -> Vec<String> {
let mut items = Vec::new();
let mut item = String::new();
let chars: Vec<char> = text.chars().collect();
let mut at = 0;
while at < chars.len() {
    let character = chars[at];
    if character == ',' {
        if chars.get(at + 1) == Some(&',') {
            // Two commas in a row are one comma in the item, and the
            // item goes on.
            item.push(',');
            at += 2;
            continue;
        }
        items.push(core::mem::take(&mut item));
        at += 1;
        continue;
    }
    item.push(character);
    at += 1;
}
items.push(item);
items
}
