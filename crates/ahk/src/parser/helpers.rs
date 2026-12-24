use super::*;

impl Parser {
    // -- helpers ------------------------------------------------------------------

    /// The escape character of the line.
    ///
    /// Measured on the binary of v1.1.37.02: the `#EscapeChar` of the v1
    /// changes the character that escapes, and it holds from the line of the
    /// directive onwards. The answer is the backtick when the script has no
    /// directive of the name.
    pub(super) fn the_escape_char_of_the_line(&self, line: u32) -> char {
        self.the_escape_chars
            .get(line.saturating_sub(1) as usize)
            .copied()
            .unwrap_or('`')
    }

    /// The text of the v1 whose escape character is the backtick.
    ///
    /// Measured on the binary of v1.1.37.02: the `#EscapeChar` of the v1
    /// changes the character that escapes, and the escape of a line holds for
    /// the texts of that line -- the parameter of a command, the value of an
    /// assignment, and the text that a refusal names. The tree reads the
    /// escapes with the backtick, so the text is written again with the
    /// backtick as the escape character: the escape of the line carries the
    /// character that comes after it, the escape that carries itself is the
    /// literal character, and a backtick that the escape of the line does not
    /// carry is a literal one.
    ///
    /// Measured on the binary of v1.1.37.02: the `#EscapeChar %` is refused
    /// and the `#EscapeChar ,` is not read as an escape by the v1 -- the
    /// texts of those lines are left the way the script wrote them, and the
    /// two are in `docs/pending.md`.
    pub(super) fn the_text_with_the_escape_of_the_line(&self, text: &str, line: u32) -> String {
        let escape = self.the_escape_char_of_the_line(line);
        if escape == '`' || escape == '%' || escape == ',' {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            if character == escape {
                match characters.next() {
                    // The escape that carries itself is the literal character.
                    Some(next) if next == escape => out.push(escape),
                    // The escape that carries another character is the backtick
                    // that carries it.
                    Some(next) => {
                        out.push('`');
                        out.push(next);
                    }
                    // The escape at the end of the text is dropped: measured
                    // on the binary of v1.1.37.02, with a `#EscapeChar \` the
                    // `x = a\` is the text "a".
                    None => {}
                }
                continue;
            }
            if character == '`' {
                out.push_str("``");
                continue;
            }
            out.push(character);
        }
        out
    }

    /// The comment flag of the line.
    ///
    /// Measured on the binary of v1.1.37.02: the `#CommentFlag` of the v1
    /// changes the character that begins a comment, and it holds from the line
    /// of the directive onwards. The answer is the semicolon when the script
    /// has no directive of the name.
    pub(super) fn the_comment_flag_of_the_line(&self, line: u32) -> String {
        self.the_comment_flags
            .get(line.saturating_sub(1) as usize)
            .cloned()
            .unwrap_or_else(|| String::from(";"))
    }

    /// The delimiter that separates the parameters of a command in this line.
    ///
    /// Measured on the binary of v1.1.37.02: the `#Delimiter` of the v1
    /// changes the character that separates the parameters of a command, and
    /// it holds from the line of the directive onwards.
    pub(super) fn the_delimiter_of(&self, line: u32) -> &str {
        let mut delimiter = ",";
        for (at, value) in &self.delimiters {
            if *at > line {
                break;
            }
            delimiter = value;
        }
        delimiter
    }

    /// The built-ins of the dialect that the name names.
    ///
    /// The name is the name in lower case, the way the parser writes it
    /// down: the index of the dialect has the names of its table in lower
    /// case too.
    pub(super) fn the_builtins_of_the_name(&self, name: &str) -> &[&'static crate::builtins::Builtin] {
        self.index.the_builtins_of_the_name(name)
    }

    pub(super) fn peek(&self) -> &Token {
        let index = self.position.min(self.tokens.len() - 1);
        &self.tokens[index]
    }

    #[inline(always)]
    pub(super) fn bump(&mut self) {
        self.position += 1;
    }

    pub(super) fn next(&mut self) -> Token {
        let token = self.peek().clone();
        self.position += 1;
        token
    }

    pub(super) fn at_keyword(&self, words: &[&str]) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Keyword
            && words
                .iter()
                .any(|word| token.value.eq_ignore_ascii_case(word))
    }

    /// Whether the name that comes next is the one that is asked for.
    ///
    /// Measured on the binary of v2.0.19: the `default` and
    /// the `extends` are names in v2 and not words of the dialect, and the
    /// dialect tells them apart by what comes with them.
    pub(super) fn at_the_name(&self, name: &str) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Name && token.value.eq_ignore_ascii_case(name)
    }

    /// Whether the point that comes next is in the name of the base of a
    /// class.
    ///
    /// The base of a class is a name, and the name of a class that is
    /// inside another one has the class in front: the point is in the
    /// middle of the name.
    ///
    /// Measured on the binary of v2.0.33: the classes of
    /// the controls of a window are nested classes of the class `Gui`, and
    /// `class A extends Gui.Control {` is a class of the script.
    pub(super) fn at_the_point_of_a_base(&self) -> bool {
        let Some(token) = self.tokens.get(self.position) else {
            return false;
        };
        if token.kind != TokenKind::Op || token.value != "." {
            return false;
        }
        self.tokens
            .get(self.position + 1)
            .map(|next| next.kind == TokenKind::Name)
            .unwrap_or(false)
    }

    /// Whether a colon comes after the token that the parser is at.
    pub(super) fn a_colon_comes_after(&self) -> bool {
        self.tokens
            .get(self.position + 1)
            .map(|token| token.kind == TokenKind::Op && token.value == ":")
            .unwrap_or(false)
    }

    /// Whether the dot that comes next reaches into a value.
    ///
    /// The space that comes after the dot is what tells a member from a
    /// concatenation: `o.x` reaches into the value, and `o. x` joins two
    /// values. The space that comes before the dot does not matter: `o .x`
    /// reaches into the value too.
    pub(super) fn at_member_dot(&self) -> bool {
        let token = self.peek();
        if token.kind != TokenKind::Op || token.value != "." {
            return false;
        }
        // Measured on the binary of v2.0.19: the dot that ends
        // the line and that has a space before it is the operator of the
        // concat, and the operand of it is on the line below -- `z := x .` and
        // then `"qwer"` is the text of x and the text of qwer.
        if token.spaced && self.the_dot_ends_the_line() {
            return false;
        }
        // Two consecutive dots preceded by space (`IfExist ..\..\AutoHotkey.chm`)
        // are a path argument, not a member access (while `a..b` without space
        // still goes through member-dot validation for its "Ambiguous '.'" error).
        if token.spaced
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| next.kind == TokenKind::Op && next.value == ".")
        {
            return false;
        }
        !self.the_space_after_is_there()
    }

    /// Whether the next non-newline line begins with a member dot (`.Name`),
    /// continuing a chained call like `obj\n    .Method()`.
    pub(super) fn the_next_line_begins_with_member_dot(&self) -> bool {
        if self.peek().kind != TokenKind::Newline {
            return false;
        }
        let mut at = self.position;
        while self
            .tokens
            .get(at)
            .is_some_and(|t| t.kind == TokenKind::Newline)
        {
            at += 1;
        }
        let Some(dot) = self.tokens.get(at) else {
            return false;
        };
        if dot.kind != TokenKind::Op || dot.value != "." {
            return false;
        }
        self.tokens
            .get(at + 1)
            .is_some_and(|next| !next.spaced && next.kind != TokenKind::Newline && next.kind != TokenKind::Eof)
    }

    /// Whether the dot that comes next ends the line.
    ///
    /// Measured on the binary of v2.0.19: the line that ends
    /// with the dot of the concat continues on the next one, and the operand
    /// of the concat is there.
    pub(super) fn the_dot_ends_the_line(&self) -> bool {
        self.tokens
            .get(self.position + 1)
            .map(|token| token.kind == TokenKind::Newline)
            .unwrap_or(false)
    }

    /// Whether a space comes after the token that is being looked at.
    ///
    /// The space belongs to the token that comes next, and that is what
    /// tells a member from a concatenation.
    pub(super) fn the_space_after_is_there(&self) -> bool {
        self.tokens
            .get(self.position + 1)
            .map(|token| token.spaced)
            .unwrap_or(false)
    }

    /// Whether the bracket that comes next reaches into a value.
    ///
    /// A bracket with no space before it is the item of the value; a
    /// bracket with a space before it opens the array of v2. The space
    /// is the reason, the same way it is for the dot.
    pub(super) fn at_member_bracket(&self) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Op && token.value == "[" && !token.spaced
    }

    /// Whether the token that comes after the one that is there makes a class
    /// declaration.
    ///
    /// A name is the name of the class, and the two things that v2 refuses
    /// by name -- a reserved word and a number -- are refused as the name of
    /// a class, so the declaration is what the parser reads.
    pub(super) fn a_class_declaration_comes_next(&self) -> bool {
        match self.tokens.get(self.position + 1) {
            Some(token) => {
                if matches!(
                    token.kind,
                    TokenKind::Name | TokenKind::Keyword | TokenKind::Number
                ) {
                    return true;
                }
                // Measured on the binary of v2.0.19: a name that is a text
                // with a brace after it is a class declaration attempted --
                // the `class "x" {` is refused with the brace unexpected.
                token.kind == TokenKind::String
                    && self
                        .tokens
                        .get(self.position + 2)
                        .is_some_and(|next| next.kind == TokenKind::Op && next.value == "{")
            }
            None => false,
        }
    }

    pub(super) fn at_op(&self, operators: &[&str]) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Op && operators.contains(&token.value.as_str())
    }

    pub(super) fn expect_op(&mut self, operator: &str) -> Result<Token, SyntaxError> {
        let at = self.position;
        let token = self.next();
        // Measured on the binary of v2.0.19: the character
        // that is where a bracket was expected is an illegal character in
        // an expression, and the text of the expression is named.
        if token.kind == TokenKind::Op && the_token_is_an_illegal_character(self.dialect, &token) {
            return Err(self.the_error_of_the_illegal_character(at, true));
        }
        if token.kind != TokenKind::Op || token.value != operator {
            // Measured on the binary of v2.0.19: the bracket
            // that is not there is named, and the statement that holds it is
            // named with it. A brace that closes a block is named before the
            // bracket.
            let named = if matches!(operator, ")" | "]")
                && token.kind == TokenKind::Op
                && token.value == "}"
            {
                format!("Missing {operator:?} before \"}}\"")
            } else {
                format!("Missing {operator:?}")
            };
            return Err(SyntaxError {
                message: self.the_message_of_a_bracket(
                    &named,
                    &self.the_source_of_the_statement_of_the_line(token.line),
                ),
                line: token.line,
                column: token.column,
            });
        }
        Ok(token)
    }

    /// The failure of the bracket that is not closed, with the line of the
    /// bracket that opens it.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-26: the line of the
    /// refusal is the line of the bracket that opens the one that is not
    /// closed, and not the line where the script ends: the `x := [` of one
    /// line and the `1` of the next are refused with the line of the first.
    pub(super) fn the_error_with_the_line_of_the_open_bracket(
        &self,
        error: SyntaxError,
        open_line: u32,
    ) -> SyntaxError {
        SyntaxError {
            message: error.message,
            line: open_line,
            column: error.column,
        }
    }

    /// The failure of the bracket that is not closed.
    ///
    /// Measured on the binary of v2.0.19: the bracket that is
    /// not closed is the failure, and not the operand that is not there
    /// inside it: `x := f(1,` is a "Missing ")" and not a "Missing
    /// operand.". A brace that closes a block is named before the bracket.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-26: the line of the
    /// refusal is the line of the bracket that opens the one that is not
    /// closed, and not the line where the script ends: the `x := [` of one
    /// line and the `1` of the next are refused with the line of the first.
    /// The text that the refusal names is the statement whole.
    pub(super) fn the_error_of_the_bracket(
        &self,
        error: SyntaxError,
        closing: &str,
        open_line: u32,
    ) -> SyntaxError {
        // The spread that is not the last argument is refused with its own
        // wording, and the missing bracket is not the reason: the text that
        // it names begins at the star, and the refusal keeps it inside the
        // list of another call too.
        if error.message.contains("\n     Specifically: *") {
            return error;
        }
        let (message, line) = if error.message.starts_with("Missing operand.") {
            // Measured on the binary of v2.0.19: the bracket that is there
            // keeps the "Missing operand." -- the `(1 + * 2)` names the
            // operator that wants the operand -- and only the bracket that
            // is not there, the line that ended, becomes "Missing )".
            let closing_is_there = self.tokens[self.position.saturating_sub(1)..]
                .iter()
                .take_while(|token| token.line == error.line)
                .any(|token| token.kind == TokenKind::Op && token.value == closing);
            if closing_is_there {
                return error;
            }
            (format!("Missing {closing:?}"), error.line)
        } else if error.message.starts_with("Unexpected \"}\"") {
            // The brace that closes the block is on the line of the failure,
            // and the text that is named is the statement and that line.
            let line = self
                .tokens
                .get(self.position.saturating_sub(1))
                .map(|token| token.line)
                .unwrap_or(error.line);
            (format!("Missing {closing:?} before \"}}\""), line)
        } else {
            return error;
        };
        SyntaxError {
            message: self.the_message_of_a_bracket(
                &message,
                &self.the_source_of_the_statement_of_the_line(line),
            ),
            line: open_line,
            column: error.column,
        }
    }

    /// The message of the bracket that is not there or that closes nothing.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the bracket and nothing else: the `x := (1` is a "Missing ")" and
    /// the line of the script is not under it. The v2 names the line of the
    /// script under it.
    pub(super) fn the_message_of_a_bracket(&self, message: &str, text: &str) -> String {
        if self.dialect.the_bracket_is_named_alone() {
            return message.to_string();
        }
        format!("{message}\n     Specifically: {text}")
    }

    /// The message of the token that is not wanted.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the bracket and nothing else: the `x := )` is an "Unexpected ")""
    /// and the line of the script is not under it. The v2 names the line of
    /// the script under it.
    pub(super) fn the_message_of_an_unexpected_token(&self, token: &Token) -> String {
        let message = format!("Unexpected {:?}", token.value);
        if self.dialect.the_bracket_is_named_alone() && the_token_is_a_bracket(token) {
            return message;
        }
        format!(
            "{message}\n     Specifically: {}",
            the_source_of_the_line(self, token.line)
        )
    }

    /// The failure of the bracket that is not closed, at a place of its own.
    pub(super) fn the_error_of_a_missing_bracket(&self, closing: &str, line: u32, column: u32) -> SyntaxError {
        SyntaxError {
            message: self.the_message_of_a_bracket(
                &format!("Missing {closing:?}"),
                &self.the_source_of_the_statement_of_the_line(line),
            ),
            line,
            column,
        }
    }

    /// The statement that holds the failure, and the line that it is in.
    ///
    /// Measured on the binary of v2.0.19: the text that is
    /// named is the statement and the line of the failure, and the newline
    /// between them is a space.
    pub(super) fn the_source_of_the_statement_of_the_line(&self, line: u32) -> String {
        let mut end = self.statement_start;
        while end < self.tokens.len()
            && self.tokens[end].line <= line
            && self.tokens[end].kind != TokenKind::Eof
        {
            end += 1;
        }
        the_source_of_a_definition(self, self.statement_start, end)
    }

    pub(super) fn skip_newlines(&mut self) {
        while self.peek().kind == TokenKind::Newline {
            self.position += 1;
        }
    }

    /// Whether the parser may go past the newlines that are at this place
    /// inside a bracket.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 reads the line that comes
    /// after a line whose bracket is not closed as a line of its own, unless it
    /// begins with a continuation line of the v1 -- `x := (1,` and `, 2)` is
    /// one line, and `x := (1` and `+ 2)` is one line. The v2 reads the list in
    /// more than one line.
    pub(super) fn the_newlines_inside_a_bracket_may_be_skipped(&self, at: usize) -> bool {
        if !self.dialect.the_list_ends_at_the_end_of_the_line() {
            return true;
        }
        if self.tokens.get(at).map(|token| token.kind) != Some(TokenKind::Newline) {
            return true;
        }
        self.the_next_line_is_a_continuation_line_of_the_v1(at)
    }

    /// The newlines of a list that may be written in more than one line.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 reads the line that comes
    /// after a line whose bracket is not closed as a line of its own, and the
    /// bracket that the end of the line does not close is the "Missing" of the
    /// v1 -- a refusal that waits for the lines that come after it.
    pub(super) fn skip_the_newlines_of_a_list(&mut self) -> Result<(), SyntaxError> {
        if let Some(refusal) = self.the_refusal_of_the_bracket_that_the_line_does_not_close() {
            return Err(refusal);
        }
        self.skip_newlines();
        Ok(())
    }

    /// The refusal of the bracket that the end of the line does not close.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 names the bracket and
    /// nothing else, and the line of the refusal is the line of the bracket
    /// that opens the list. The v2 reads the list in more than one line, so it
    /// has no such refusal.
    pub(super) fn the_refusal_of_the_bracket_that_the_line_does_not_close(&self) -> Option<SyntaxError> {
        let closing = self.expected_bracket?;
        if self.peek().kind != TokenKind::Newline {
            return None;
        }
        if self.the_newlines_inside_a_bracket_may_be_skipped(self.position) {
            return None;
        }
        let line = self
            .tokens
            .get(self.position.saturating_sub(1))
            .map(|token| token.line)
            .unwrap_or(1);
        let message = format!("Missing {closing:?}");
        Some(SyntaxError {
            message: self.the_message_of_a_bracket(
                &message,
                &self.the_source_of_the_statement_of_the_line(line),
            ),
            line,
            column: 1,
        })
    }

    /// The refusal of a line that begins with a bracket that closes nothing.
    ///
    /// Measured on the binary of v1.1.37.02: a line that begins with `)` or
    /// `]` -- and that does not close a section -- is refused at the load with
    /// "This line does not contain a recognized action." and the line itself,
    /// without its comment and without the whitespace around it. A bracket
    /// that is not the first token of its line is the "Unexpected" of the v1.
    pub(super) fn the_refusal_of_a_line_that_begins_with_a_closing_bracket(&self) -> Option<SyntaxError> {
        if !self
            .dialect
            .the_line_that_begins_with_a_closing_bracket_holds_no_action()
        {
            return None;
        }
        let token = self.peek();
        if token.kind != TokenKind::Op || !matches!(token.value.as_str(), ")" | "]") {
            return None;
        }
        if !self.in_the_action_of_a_hotkey
            && ((self.dialect.policy().parser.the_hotkeys_are_labels && self.the_line_carries_a_hotkey())
                || (self.dialect.policy().parser.the_hotkeys_are_of_the_v2
                    && self.the_line_carries_a_hotkey_of_the_v2()))
        {
            return None;
        }
        let first_of_the_line = !self.tokens[..self.position]
            .iter()
            .rev()
            .take_while(|before| before.line == token.line)
            .any(|before| before.kind != TokenKind::Newline)
            // Measured on the binary of v1.1.37.02: the rest of the line of a
            // brace that closes nothing is a statement of its own, and the
            // bracket that begins it closes nothing.
            || self.the_rest_of_the_line == Some((token.line, token.column));
        if !first_of_the_line {
            return None;
        }
        Some(SyntaxError {
            message: format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                self.the_text_of_the_line_and_of_the_lines_that_continue_it(
                    token.line,
                    token.column,
                )
            ),
            line: token.line,
            column: token.column,
        })
    }

    /// Whether the line that comes begins with a comma.
    ///
    /// Measured on the binary of v2.0.19: a line that begins
    /// with a comma continues the statement of the line before it, and the
    /// comma is the first thing of the line.
    pub(super) fn the_next_line_begins_with_a_comma(&self) -> bool {
        if self.peek().kind != TokenKind::Newline {
            return false;
        }
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        self.tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Op && token.value == ",")
            .unwrap_or(false)
    }

    /// Whether the statement ends here: at the end of the line, at the end
    /// of the script, or at the end of a block.
    pub(super) fn at_end_of_statement(&self) -> bool {
        let token = self.peek();
        token.kind == TokenKind::Newline
            || token.kind == TokenKind::Eof
            || (token.kind == TokenKind::Op && token.value == "}")
    }

    pub(super) fn error(&self, message: impl Into<String>) -> SyntaxError {
        let token = self.peek();
        SyntaxError {
            message: message.into(),
            line: token.line,
            column: token.column,
        }
    }

    /// The complaint of the parser, at the place of a token.
    ///
    /// The refusal of a command of the v1 names the line of the command:
    /// measured on the binary of v1.1.37.02, the `SetTitleMatchMode, 5` of
    /// the fourth line is refused with "(4)", and the parser is already in
    /// the line of the next one when it refuses the command.
    pub(super) fn error_at(&self, token: &Token, message: impl Into<String>) -> SyntaxError {
        SyntaxError {
            message: message.into(),
            line: token.line,
            column: token.column,
        }
    }

    /// The expression of a statement begins.
    ///
    /// Measured on the binary of v2.0.19: the error of the
    /// operator that may not follow a literal text is named when the
    /// expression that holds the operator is done, and the text it names
    /// is the operator and the rest of that expression.
    pub(super) fn the_expression_begins(&mut self) {
        self.expressions.push(self.position);
    }

    /// The expression of a statement is done.
    ///
    /// The error is named here, when this expression is the one that holds
    /// the operator. The command of v2 is a call whose parentheses are not
    /// written, and the text that names the operator carries the one that
    /// closes it.
    pub(super) fn the_expression_is_done(&mut self, end: usize, closed: bool) -> Result<(), SyntaxError> {
        let start = self.expressions.pop().unwrap_or(0);
        let Some(pending) = self.pending_literal.take() else {
            return Ok(());
        };
        if pending.at < start || pending.at >= end {
            // The operator is not in this expression: it is in another one,
            // and that one names the error.
            self.pending_literal = Some(pending);
            return Ok(());
        }
        Err(self.the_literal_error(&pending, end, closed))
    }

    /// The expression of a statement, with the error that it may carry.
    pub(super) fn the_expression_of_a_statement(&mut self) -> Result<Node, SyntaxError> {
        // Measured on the binary of v1.1.37.02: a percent sign followed by a
        // space or a tab at the start of an expression parameter forces the
        // expression, and the percent sign is omitted before the expression is
        // parsed (`x := % var1 "bar"`, `Global var3 := % var2 " test"`).
        // Inside an expression (`x := 10 % 3`), or when nothing follows it
        // (`x := % `), the percent sign opens a variable reference instead.
        if self.dialect.is_the_v1()
            && self.at_op(&["%"])
            && self.tokens.get(self.position + 1).is_some_and(|next| {
                next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
            })
        {
            self.next();
        }
        self.the_expression_begins();
        let node = self.parse_expression()?;
        self.the_expression_is_done(self.position, false)?;
        Ok(node)
    }

    /// A single comma-delimited expression inside a statement (stops at a
    /// top-level `,` rather than consuming comma-separated items, e.g. for
    /// class property declarations `static A := 1, B := 2`).
    pub(super) fn the_single_expression_of_a_statement(&mut self) -> Result<Node, SyntaxError> {
        if self.dialect.is_the_v1()
            && self.at_op(&["%"])
            && self.tokens.get(self.position + 1).is_some_and(|next| {
                next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
            })
        {
            self.next();
        }
        self.the_expression_begins();
        let node = self.parse_binary(precedence::COMMA + 1)?;
        self.the_expression_is_done(self.position, false)?;
        Ok(node)
    }

    /// The expression of a statement that begins with a value.
    ///
    /// Measured on the binary of v2.0.19: the expression of
    /// a statement may begin with a value that is already read -- the call
    /// of a statement, or the member of one -- and the operators and the
    /// concatenation of v2 that follow it are a part of it. The value of
    /// the expression is thrown away.
    pub(super) fn the_expression_after(&mut self, value: Node) -> Result<Node, SyntaxError> {
        self.the_expression_begins();
        let value = self.parse_binary_after(value, precedence::COMMA)?;
        self.the_expression_is_done(self.position, false)?;
        Ok(value)
    }

    /// The operator that may not follow a literal text.
    ///
    /// The line and the column are the ones of the expression that holds
    /// the operator: v2 names the expression and not the operator.
    pub(super) fn the_pending_literal(&self, at: usize) -> PendingLiteral {
        let start = self.expressions.last().copied().unwrap_or(at);
        let token = self.tokens.get(start);
        PendingLiteral {
            at,
            line: token.map(|token| token.line).unwrap_or(0),
            column: token.map(|token| token.column).unwrap_or(1),
        }
    }

    /// The error of the operator that may not follow a literal text.
    ///
    /// Measured on the binary of v2.0.19: the text that is
    /// named is the operator and the rest of the expression that holds it.
    pub(super) fn the_literal_error(&self, pending: &PendingLiteral, end: usize, closed: bool) -> SyntaxError {
        let mut text = the_source_of_the_tokens(self, pending.at, end);
        if closed {
            text.push(')');
        }
        SyntaxError {
            message: format!(
                "Unexpected operator following literal string.\n     Specifically: {text}"
            ),
            line: pending.line,
            column: pending.column,
        }
    }

}
