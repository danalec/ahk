//! The parser: a recursive descent over the tokens.
//!
//! A port of the parser of the archived Python implementation. The grammar,
//! in one screen::
//!
//! ```text
//! script    := statement*
//! statement := assignment | send | click | mousemove | sleep | run | pixelget
//!            | screenshot | msg | if | switch | while | loop | break | continue
//!            | return | exitapp | function
//! assignment:= NAME ('=' | ':=' | '+=' | '-=' | '.=') expression
//! send      := ('Send' | 'SendText') senditem (',' senditem)*
//! senditem  := STRING | '{' keyname '}' | expression
//! click     := 'Click' expression (',' expression)? (',' 'button'?)?
//! mousemove := 'MouseMove' expression ',' expression
//! if        := 'If' expression '::'? block ('ElseIf' expression '::'? block)* ('Else' '::'? block)?
//! switch    := 'Switch' expression '::'? '{' case* '}'
//! case      := 'Case' expression (block | ':' statement*) | 'Default' (block | ':' statement*)
//! while     := 'While' expression '::'? block
//! loop      := 'Loop' expression? '::'? block
//! for       := 'For' (name (',' name)?)? 'in' expression '::'? block
//! function  := NAME '(' parameters ')' block
//! array     := '[' (expression (',' expression)*)? ']'
//! ```
//!
//! Expressions are the usual ones: numbers, strings, variables, the
//! arithmetic and comparison operators, `and`/`or`/`not` (and their
//! `&&`/`||`/`!` spellings), the dot for string concatenation, and the
//! literal of an array between brackets.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{
    AccessBody, AccessDef, AssignOp, BinaryOp, Branch, Case, Catch, ClassDefNode, Declarations,
    DeclareKind, Declared, DynamicPiece, FieldDef, ForNode, FunctionDefNode, LegacyForm,
    LegacyIfNode, LiteralValue, LoopKind, LoopNode, MemberName, MethodDef, Node, ObjectItem,
    Parameter, PropertyDef, TryNode, UnaryOp, WhileNode,
};
use crate::lexer::{SyntaxError, TheRefusal, Token, TokenKind};

/// The shape of a `super`, the way v2 reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TheShapeOfASuper {
    /// The keyword alone: `super`.
    Bare,
    /// The method of the base: `super.m` and `super.m()`.
    Member,
    /// The item of the base: `super["x"]`.
    Item,
    /// The call of the base: `super()`.
    Call,
}

/// The shape of a `super`, and the text of it.
///
/// The text is the source as it stands: `super.m(1, 2)` is written back
/// with the space after the comma.
///
/// Measured on the binary of v2.0.19: a statement of v2 is a
/// call, and the member that is not called is written with the parentheses
/// of a call -- "super.x()". In an expression the text is the source, and
/// the parentheses are not there -- "super.x".
fn the_shape_of_a_super(
    parser: &Parser,
    start: usize,
    as_a_statement: bool,
) -> (TheShapeOfASuper, String) {
    let tokens = &parser.tokens;
    let mut end = start + 1;
    let mut shape = TheShapeOfASuper::Bare;
    let mut called = false;
    if let Some(token) = tokens.get(end) {
        if token.kind == TokenKind::Op && token.value == "." {
            // The member: `super.m` and `super.m()`. The dot reaches into
            // the value when there is no space after it.
            let name = tokens.get(end + 1);
            let is_dynamic_member = name
                .map(|token| !token.spaced && token.kind == TokenKind::Op && token.value == "%")
                .unwrap_or(false);
            let is_member = name.map(|token| !token.spaced).unwrap_or(false)
                && name
                    .map(|token| token.kind == TokenKind::Name || token.kind == TokenKind::Keyword)
                    .unwrap_or(false);
            if is_member || is_dynamic_member {
                if is_dynamic_member {
                    let mut close = end + 2;
                    while let Some(tok) = tokens.get(close) {
                        if tok.kind == TokenKind::Op && tok.value == "%" {
                            close += 1;
                            break;
                        }
                        close += 1;
                    }
                    end = close;
                } else {
                    end += 2;
                }
                shape = TheShapeOfASuper::Member;
                // The call: the parentheses and what is inside them.
                if let Some(open) = tokens.get(end)
                    && open.kind == TokenKind::Op && open.value == "(" {
                        end = the_end_of_a_group(tokens, end);
                        called = true;
                    }
            }
        } else if token.kind == TokenKind::Op && token.value == "[" {
            // The item: `super["x"]`.
            end = the_end_of_a_group(tokens, end);
            shape = TheShapeOfASuper::Item;
        } else if token.kind == TokenKind::Op && token.value == "(" {
            // The call: `super()`.
            end = the_end_of_a_group(tokens, end);
            shape = TheShapeOfASuper::Call;
            called = true;
        }
    }
    let mut text = the_source_of_the_tokens(parser, start, end);
    // A member that is not called is a function, and a statement of v2 is a
    // call: the text of it carries the parentheses.
    if as_a_statement && shape == TheShapeOfASuper::Member && !called {
        text.push_str("()");
    }
    (shape, text)
}

/// The index just after the group that opens at `start`.
///
/// The brackets nest, and a string is one token, so the brackets of a
/// string do not count.
fn the_end_of_a_group(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0usize;
    let mut index = start;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.kind == TokenKind::Op {
            match token.value.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return index + 1;
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    tokens.len()
}

/// The text of a parameter whose lines continue one another, the way the v1
/// joins them.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the continuation line): every line is trimmed at both ends,
/// a single space is written before the line that continues unless it begins
/// with a comma, and the lines that are blank are not a part of it.
fn the_text_of_the_lines_that_continue(text: &str) -> String {
    let mut joined = String::new();
    for line in text.split('\n') {
        let piece = line.trim_matches([' ', '\t', '\r']);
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

/// Whether the text is a pure number the way the v1 reads one.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`util.cpp`, `IsPureNumeric`, and `script.cpp`, which asks it for the first
/// parameter of the `MsgBox` with no negative number and no float): the text is
/// trimmed, a `+` is skipped, a negative number is not one, `0x` makes the
/// digits hexadecimal, a decimal point is not allowed, and the whitespace at
/// the end is.
fn the_text_is_a_pure_number(text: &str) -> bool {
    the_text_is_a_number_of_the_v1(text, false)
}

/// Whether the text is a pure number or a float the way the v1 reads one for
/// the fourth parameter of the `MsgBox`.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, which asks `IsPureNumeric(delimiter[2] + 1, false, true,
/// true)`): the float is allowed there, and `2.5` keeps the four parameters.
fn the_text_is_a_pure_number_or_a_float(text: &str) -> bool {
    the_text_is_a_number_of_the_v1(text, true)
}

/// Whether the fourth parameter of the `MsgBox` of the v1 is a deref that is
/// followed by nothing but a number.
///
/// Measured on the binary of v1.1.37.02: a fourth parameter that starts with
/// a deref keeps the four parameters when what comes after **that one** deref
/// is a pure number or nothing but whitespace -- `%t%`, `%t% `, `%t% 1`,
/// `%t%+1`, `%t% 0x10`, `%t% .5` and `%t% 1.5` are the timeout, and `%t% s`,
/// `%t%%t%`, `%t% 1 abc`, `%t% 1 2`, `%t% -1` and `%t% 1e3` are a part of
/// the text. A parameter that starts with a deref and has no second percent
/// sign keeps the four parameters as well: the substitution of the v1 then
/// says that the name of the variable misses its ending percent sign.
fn the_text_after_the_first_deref_is_a_number(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('%') else {
        return false;
    };
    let Some(end) = rest.find('%') else {
        return true;
    };
    the_text_is_a_pure_number_or_a_float(&rest[end + 1..])
}

/// The reading of a number of the v1: an unsigned integer or a hexadecimal
/// one, a float when it is allowed, and the scientific notation after a
/// decimal point and a digit.
fn the_text_is_a_number_of_the_v1(text: &str, allow_float: bool) -> bool {
    let text = text.trim_start_matches([' ', '\t']);
    if text.is_empty() {
        // The whitespace is a number when it is allowed, and it is.
        return true;
    }
    let mut characters = text.chars().peekable();
    if characters.peek() == Some(&'-') {
        return false;
    }
    if characters.peek() == Some(&'+') {
        characters.next();
    }
    let rest: String = characters.collect();
    let (is_hex, body) = match rest
        .strip_prefix("0x")
        .or_else(|| rest.strip_prefix("0X"))
    {
        Some(hexadecimal) => (true, hexadecimal),
        None => (false, rest.as_str()),
    };
    let mut has_a_point = false;
    let mut has_a_digit = false;
    let mut characters = body.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            ' ' | '\t' => {
                // The whitespace is allowed only at the end.
                if characters.clone().any(|c| c != ' ' && c != '\t') {
                    return false;
                }
                break;
            }
            '.' => {
                if !allow_float || has_a_point || is_hex {
                    return false;
                }
                has_a_point = true;
            }
            c if (is_hex && c.is_ascii_hexdigit()) || (!is_hex && c.is_ascii_digit()) => {
                has_a_digit = true;
            }
            c => {
                // The scientific notation: an `E` after a decimal point and a
                // digit, then a sign that may be there and a digit.
                if !c.eq_ignore_ascii_case(&'E') || !(has_a_point && has_a_digit) {
                    return false;
                }
                if matches!(characters.peek(), Some('+') | Some('-')) {
                    characters.next();
                }
                match characters.peek() {
                    Some(digit) if digit.is_ascii_digit() => {}
                    _ => return false,
                }
            }
        }
    }
    has_a_digit
}

/// The source of a range of tokens, the way the script wrote it.
///
/// The tokens know whether a space came before them, and that is what
/// makes the text: `super.m(1, 2)` keeps the space after the comma.
fn the_source_of_the_tokens(parser: &Parser, start: usize, end: usize) -> String {
    let mut text = String::new();
    for token in parser.tokens.get(start..end).unwrap_or(&[]) {
        if !text.is_empty() && token.spaced {
            text.push(' ');
        }
        text.push_str(&the_source_of_a_token(parser, token));
    }
    text
}

/// The source of a token, the way the script wrote it.
///
/// Measured on the binary of v2.0.19: the text of a token
/// keeps the quote that was written, and the name of a token that is
/// refused is the text of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that carries an escape is the name that the escape made, and the source
/// of it is the text that the script wrote: the `a``b` is the source "a``b".
fn the_source_of_a_token(parser: &Parser, token: &Token) -> String {
    if token.kind == TokenKind::Name && token.value.contains('`') {
        return the_source_of_the_name_that_carries_an_escape(parser, token);
    }
    if token.kind != TokenKind::String {
        return token.value.clone();
    }
    let quote = token.quote.unwrap_or('"');
    let mut text = String::new();
    text.push(quote);
    text.push_str(&token.value);
    text.push(quote);
    text
}

/// The tokens of the operand that holds a percent sign.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// operand of the v1 is the text that goes from its first character to the
/// first character that ends it -- the space, the tab, an operator or a
/// bracket -- and the point does not end it: the `a.b%c` is one operand.
///
/// The text of the operand is the text that the complaint of the v1 names,
/// and not the rest of the line: the `10 % 3` is refused with the operand "%"
/// and with the text "% 3" that the v2 names.
fn the_operand_of_the_percent_sign(parser: &Parser, at: usize) -> (usize, usize) {
    let mut start = at;
    while start > 0
        && the_token_is_of_an_operand(parser, &parser.tokens[start - 1])
        && !parser.tokens[start].spaced
        && !the_text_ends_the_operand(parser, start - 1)
    {
        start -= 1;
    }
    let mut end = at;
    while end + 1 < parser.tokens.len()
        && the_token_is_of_an_operand(parser, &parser.tokens[end + 1])
        && !parser.tokens[end + 1].spaced
    {
        end += 1;
    }
    (start, end + 1)
}

/// The source of the operand that holds a percent sign.
fn the_source_of_the_operand(parser: &Parser, at: usize) -> String {
    let (start, end) = the_operand_of_the_percent_sign(parser, at);
    the_source_of_the_tokens(parser, start, end)
}

/// Whether the percent sign that closes a name is in the operand of the one
/// that opens it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that the percent sign opens is closed by a percent sign of the same
/// operand: the `x := %a.b % c` is refused with the operand "%a.b", and the
/// space is what ends the operand.
fn the_closing_is_in_the_operand(parser: &Parser, open: usize, close: usize) -> bool {
    let (start, end) = the_operand_of_the_percent_sign(parser, open);
    start <= close && close < end
}

/// Whether the operand of the percent sign holds the percent sign that
/// closes the name that it opens.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name
/// that the percent sign opens is closed by a percent sign of the same
/// operand: the `a%b%` is a name that the script builds, and the `a%b` is a
/// name that is not closed. The refusal of it is "This parameter contains a
/// variable name missing its ending percent sign." and the operand of it:
/// the `a%b := 1` is refused with the operand "a%b", and the `a\b% := 1`
/// with the operand "a\b%".
fn the_operand_holds_the_closing_percent_sign(parser: &Parser, open: usize) -> bool {
    let (_, end) = the_operand_of_the_percent_sign(parser, open);
    parser.tokens[open + 1..end]
        .iter()
        .any(|token| token.kind == TokenKind::Op && token.value == "%")
}

/// Whether the failure of a condition is the failure of a character.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the v1
/// reads the characters of the condition before it reads the condition as an
/// expression, and the complaint of the characters is reported: the
/// `if (a\b = 1)` is refused with "The leftmost character above is illegal
/// in an expression." and the symbol that begins at the backslash, and the
/// `if (a"b")` with "The following variable name contains an illegal
/// character:" and the name "a"b"".
///
/// The complaint of the expression is not reported: the `if := 5` and the
/// `if 1 := 5` are accepted, the condition is false, and the body of the
/// construct does not run.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the point
/// of a member and the text of a member are complaints of their own, and they
/// are reported where they are: the `if (a.)` is refused with "Ambiguous or
/// invalid use of "."." and the text that follows the point, and the
/// `if (a."b")` with "This character is not allowed here." and the text that
/// follows the quote.
fn the_failure_is_of_a_character(error: &SyntaxError) -> bool {
    error
        .message
        .starts_with("The leftmost character above is illegal in an expression.")
        || error.message.starts_with("Illegal character in expression.")
        || error
            .message
            .starts_with("The following variable name contains an illegal character:")
        || error.message.starts_with("Ambiguous or invalid use of \".\"")
        || error.message.starts_with("This character is not allowed here.")
}

/// Whether the failure is the complaint of the percent sign.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the v1
/// opens the name of a variable with the percent sign, and the name that is
/// not closed is refused: the `if (1) a%b` is refused with "This parameter
/// contains a variable name missing its ending percent sign." and the text
/// "a%b", and the `if (1) %%` with "Empty variable reference (%%)." and the
/// text "%%".
///
/// The complaint is reported in the tail of the `if` and in the condition of
/// it, and the failure of the condition as an expression is not reported:
/// the `if := 5` is accepted.
fn the_failure_is_of_the_percent_sign(error: &SyntaxError) -> bool {
    error
        .message
        .starts_with("This parameter contains a variable name missing its ending percent sign.")
        || error.message.starts_with("Empty variable reference (%%).")
}

/// Whether the token is a part of the operand of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// operand is made of the names, of the numbers, of the words and of the
/// texts, and the percent sign and the point are a part of it: the `a.b%c`
/// is one operand.
fn the_token_is_of_an_operand(parser: &Parser, token: &Token) -> bool {
    match token.kind {
        TokenKind::Name | TokenKind::Number | TokenKind::Keyword | TokenKind::String => true,
        TokenKind::Op => {
            matches!(token.value.as_str(), "%" | ".")
                // Measured on the test suite of KeySharp (the corpus script
                // `assign-unset.ahk`) and on the notes of v2.1-alpha: the `?`
                // of the name that may be absent is glued to the name that the
                // script builds -- `o.%n?%` is one operand -- so it is a part of
                // the operand in the dialect that carries the chain of the v2.1.
                || (token.value == "?" && parser.dialect.policy().parser.the_chain_may_be_skipped)
                // Measured on the binary of the v2.0.33: the name that the
                // script builds may carry an index: the `x.%a[1]%` is the
                // variable whose name is the "a[1]", and the tree refused it
                // with "Missing ending "%"" because the bracket was not a part
                // of the operand.
                || (parser
                    .dialect
                    .the_operand_of_the_percent_sign_may_carry_a_bracket()
                    && matches!(token.value.as_str(), "[" | "]" | "(" | ")"))
        }
        _ => false,
    }
}

/// Whether the text ends the operand of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// that begins an operand is not one: the v1 goes past it, and the operand
/// begins after it. The `"a"b%c` is refused with the operand "b%c".
///
/// The text that is inside an operand is a part of it: the `a."b"%c` is one
/// operand, and the point of it is the point of the member.
fn the_text_ends_the_operand(parser: &Parser, at: usize) -> bool {
    if parser.tokens[at].kind != TokenKind::String {
        return false;
    }
    if parser.tokens[at].spaced {
        return true;
    }
    match at
        .checked_sub(1)
        .and_then(|before| parser.tokens.get(before))
    {
        None => true,
        Some(token) => !the_token_is_of_an_operand(parser, token),
    }
}

/// The source of the name that carries an escape.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the source
/// of the name is the text of the script, and not the name that the escape
/// made: the `a``b` is the source "a``b".
fn the_source_of_the_name_that_carries_an_escape(parser: &Parser, token: &Token) -> String {
    let Some(line) = parser.lines.get(token.line as usize - 1) else {
        return token.value.clone();
    };
    let characters: Vec<char> = line.chars().collect();
    let start = (token.column as usize).saturating_sub(1);
    let mut end = start;
    while end < characters.len()
        && !crate::lexer::the_character_ends_the_symbol_of_the_v1(characters[end])
    {
        end += 1;
    }
    characters[start..end].iter().collect()
}

/// Whether the value may be written to.
///
/// Measured on the binary of v2.0.19: the increment of a
/// value that cannot be written is refused at the load, and it is an
/// "Invalid assignment.".
fn the_value_can_be_written(node: &Node) -> bool {
    match node {
        Node::Var { .. }
        | Node::Property { .. }
        | Node::Index { .. }
        | Node::DynamicName { .. }
        | Node::Assign { .. }
        | Node::AssignDynamic { .. } => true,
        Node::Unary {
            op: UnaryOp::PreIncrement | UnaryOp::PreDecrement,
            ..
        } => true,
        Node::Group { items, .. } if items.len() == 1 => the_value_can_be_written(&items[0]),
        _ => false,
    }
}

fn strip_trailing_comment_in_text(s: &str) -> &str {
    let mut prev: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        if ch == ';' && matches!(prev, Some(' ' | '\t')) {
            return &s[..idx];
        }
        prev = Some(ch);
    }
    s
}

fn node_contains_active_op(node: &Node) -> bool {
    match node {
        Node::Ternary { .. }
        | Node::Call { .. }
        | Node::MethodCall { .. }
        | Node::CallValue { .. }
        | Node::ConcatCall { .. }
        | Node::MethodCallByKey { .. }
        | Node::CallDynamic { .. }
        | Node::Assign { .. }
        | Node::AssignDynamic { .. }
        | Node::AssignProperty { .. }
        | Node::AssignIndex { .. }
        | Node::AssignCall { .. } => true,
        Node::Unary { op, operand, .. } => {
            matches!(
                op,
                UnaryOp::PreIncrement
                    | UnaryOp::PreDecrement
                    | UnaryOp::PostIncrement
                    | UnaryOp::PostDecrement
            ) || node_contains_active_op(operand)
        }
        Node::Binary { left, right, .. } => {
            node_contains_active_op(left) || node_contains_active_op(right)
        }
        Node::Group { items, .. } => items.iter().any(node_contains_active_op),
        Node::Property { target, .. } => node_contains_active_op(target),
        Node::Index {
            target,
            index,
            also,
            ..
        } => {
            node_contains_active_op(target)
                || node_contains_active_op(index)
                || also.iter().any(node_contains_active_op)
        }
        Node::Maybe { value, .. } => node_contains_active_op(value),
        _ => false,
    }
}

/// Whether the increment of this value is refused at the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 does not refuse the
/// increment at the load, whatever the operand is: the `x := ++5`, the
/// `x := "a"++`, the `x := ("a")++`, the `x := f()++` and the `x := ++f()` are
/// scripts that run, and the value of the expression is the empty text
/// (`source/script_expression.cpp`, the four increments: "the target isn't a
/// var.  Fall through to below to yield blank result"). The v2 refuses it at
/// the load.
fn the_increment_of_the_value_is_refused(
    dialect: &dyn crate::dialect::Dialect,
    node: &Node,
) -> bool {
    if dialect.the_increment_of_a_literal_is_blank() {
        return false;
    }
    !the_value_can_be_written(node)
}

/// Whether the increment of this value is the operand that is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the operand that is not a
/// literal and that cannot be written is not written at all, and the value of
/// the expression is the empty text that poisons the operation that holds it --
/// the `x := 1 + f()++` and the `x := f()++ + 1` answer the empty text.
fn the_increment_of_the_value_is_the_operand_that_is_not_there(
    dialect: &dyn crate::dialect::Dialect,
    node: &Node,
) -> bool {
    dialect.the_operand_that_is_not_there_poisons_the_value_that_holds_it()
        && !the_value_can_be_written(node)
        && !matches!(node, Node::Literal { .. })
}

/// The source of the head of a statement, the way v2 writes it.
///
/// The text stops before the body, and the space that was written before
/// the body is part of it: the head of `Loop Read {` is "Loop Read ".
///
/// Measured on the binary of v2.0.19: the command that
/// wants a parameter that is not there names the text of its head.
fn the_source_of_the_head(parser: &Parser, head: usize, body: usize) -> String {
    let mut text = the_source_of_the_tokens(parser, head, body);
    if parser
        .tokens
        .get(body)
        .map(|token| token.spaced)
        .unwrap_or(false)
    {
        text.push(' ');
    }
    text
}

/// Whether the kind is one of the loops of v2.
///
/// The loop of a count and the loops of a kind are the same statement,
/// and the name of the kind is part of it.
fn the_loop_of_the_kind(kind: &str) -> bool {
    matches!(
        kind,
        "Loop" | "Loop Files" | "Loop Reg" | "Loop Read" | "Loop Parse"
    )
}

/// The name of the statement of the loop, as the messages of v2 write it.
///
/// The loop of a count is "Loop", and the loop of a kind is the kind
/// with it: "Loop Read".
fn the_name_of_the_loop(kind: &str) -> String {
    if kind.is_empty() {
        "Loop".to_string()
    } else {
        format!("Loop {kind}")
    }
}

/// The number of the parameters that a loop of a kind takes.
///
/// Measured on the binary of v2.0.19: `Loop Read`,
/// `Loop Files` and `Loop Reg` take two parameters, and `Loop Parse`
/// takes three.
fn the_number_of_parameters_of_a_loop(kind: LoopKind) -> usize {
    match kind {
        LoopKind::Parse => 3,
        _ => 2,
    }
}

/// The source of a token and of what comes after it, in its line.
///
/// Measured on the binary of v2.0.19: the value that came
/// too close is named, and the rest of the line is named with it. The
/// newline that ends the line is not part of it: the block that the error
/// printer writes ends with a newline of its own, and the text that the
/// error names is the block without it.
fn the_source_of_the_rest_of_the_line(parser: &Parser, start: usize) -> String {
    let end = the_end_of_the_line_of(parser, start);
    the_source_of_the_tokens(parser, start, end)
}

/// The place where the line of a token ends.
///
/// The newline that ends the line is not a part of it.
fn the_end_of_the_line_of(parser: &Parser, start: usize) -> usize {
    let mut end = start;
    while end < parser.tokens.len()
        && parser.tokens[end].line == parser.tokens[start].line
        && parser.tokens[end].kind != TokenKind::Newline
    {
        end += 1;
    }
    end
}

/// Whether an expression fragment (such as a `#HotIf` condition) has unclosed
/// `(` or `[` outside string literals, indicating continuation on the next line.
fn has_unclosed_delimiters(text: &str) -> bool {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == '`' {
                let _ = chars.next();
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}

/// Whether the refusal is of the load of the script, and not of an
/// expression of it.
///
/// Measured on the binary of the v2.0.33 on 2026-11-26: the script is
/// loaded in two phases -- the lines of it are read and classified, and the
/// expressions of them are parsed after -- and the refusal of the load is
/// the one that is reported, whatever the order of the lines.
///
/// The refusals of the load are the ones of the declarations, of the
/// blocks, of the directives, of the labels and of the hotkeys, and the
/// text that is not closed. Every other refusal is the refusal of an
/// expression.
///
/// The probe is `scripts/measure-the-phases.py`.
fn the_refusal_is_of_the_load(message: &str) -> bool {
    if message.starts_with("Unexpected declaration.")
        || message.starts_with("Unexpected \"}\"")
        || message.starts_with("Unexpected \"{\"")
        || message.starts_with("Missing \"}\"")
        || message.starts_with("Missing \")\"")
        || message.starts_with("Unexpected \"Else\"")
        || message.starts_with("Unexpected \"Catch\"")
        || message.starts_with("Unexpected \"Finally\"")
        || message.starts_with("Duplicate label.")
        || message.starts_with("Duplicate hotkey.")
        // The text that is not closed is refused when the lines of the
        // script are read, and it is a refusal of the load.
        || message.starts_with("Missing close-quote")
        || message.starts_with("Missing \"\"")
        || message.starts_with("Missing \"'\"")
    {
        return true;
    }
    // The directive that is not one is refused when the lines of the script
    // are read, and the hash of it is the text that is named.
    message.starts_with("This line does not contain a recognized action.")
        && message.contains("\n     Specifically: #")
}

/// Whether the refusal is the one of a bracket that the end of the line does
/// not close.
///
/// Measured on the binary of v1.1.37.02: the refusal of the bracket that is
/// not closed waits for the lines that come after it, and a line that holds no
/// action is reported even when it comes after the line of the bracket.
fn the_refusal_is_of_a_bracket_that_is_not_closed(message: &str) -> bool {
    message.starts_with("Missing \")\"") || message.starts_with("Missing \"]\"")
}

/// The message of a failure of a command-style call.
///
/// Measured on the binary of v2.0.19: the command of v2 is a
/// call whose parentheses are not written, and the text that names the
/// operator carries the one that closes it.
fn the_message_of_a_command(mut error: SyntaxError) -> SyntaxError {
    // The bracket that closes nothing is a failure of the statement, and not
    // of the parameters of the command: the parenthesis of the call is not a
    // part of the text that it names.
    //
    // Measured on the binary of the v2.0.33 on 2026-11-26: the `msgbox "a",
    // )` is refused with "Unexpected ")" and the line of the script, and the
    // parenthesis that closes the call is not in it.
    if error.message.starts_with("Unexpected \")\"")
        || error.message.starts_with("Unexpected \"]\"")
        || error.message.starts_with("Unexpected \"}\"")
    {
        return error;
    }
    // The bracket that is not there is not a failure of the parameters, and
    // it is not named with the parenthesis of the call.
    //
    // The line that holds no action is named with the line itself, and the
    // parenthesis of the call is not a part of it.
    if !error.message.starts_with("Missing \"")
        && !error
            .message
            .starts_with("This line does not contain a recognized action.")
        && error.message.contains("\n     Specifically: ")
    {
        error.message.push(')');
    }
    error
}

/// The source of a definition, the way v2 writes it.
///
/// A definition may be written in more than one line, and v2 writes the
/// source of it in one: the newline is a space.
///
/// Measured on the binary of v2.0.19: the source of
/// "static class Inner { }" is written with a space.
fn the_source_of_a_definition(parser: &Parser, start: usize, end: usize) -> String {
    the_source_with_the_newlines_as_spaces(parser, start, end)
}

/// The source of a range of tokens, with the newlines as spaces.
///
/// Measured on the binary of v2.0.19: a definition may be
/// written in more than one line, and v2 writes the source of it in one:
/// the newline is a space. The refusal of an illegal character writes the
/// text of it in one line too.
fn the_source_with_the_newlines_as_spaces(parser: &Parser, start: usize, end: usize) -> String {
    let mut text = String::new();
    let mut after_a_newline = false;
    for token in parser.tokens.get(start..end).unwrap_or(&[]) {
        if token.kind == TokenKind::Newline {
            if !text.is_empty() {
                after_a_newline = true;
            }
            continue;
        }
        if !text.is_empty() && (token.spaced || after_a_newline) {
            text.push(' ');
        }
        after_a_newline = false;
        text.push_str(&the_source_of_a_token(parser, token));
    }
    text
}

/// The number of the brackets that are open before a place.
///
/// The braces of the blocks are not the brackets of an expression: the
/// parser counts the blocks it is inside, and they are taken away from the
/// count by the caller.
fn the_brackets_that_are_open_before(parser: &Parser, at: usize) -> usize {
    let mut need = 0usize;
    let mut open = 0usize;
    for index in (0..at.min(parser.tokens.len())).rev() {
        let token = &parser.tokens[index];
        if token.kind != TokenKind::Op {
            continue;
        }
        match token.value.as_str() {
            ")" | "]" | "}" => need += 1,
            "(" | "[" | "{" => {
                if need > 0 {
                    need -= 1;
                } else {
                    open += 1;
                }
            }
            _ => {}
        }
    }
    open
}

/// The end of the expression that the refusal of a method call names.
///
/// Measured on the binary of v1.1.37.02 through the probe launcher: the text
/// of the refusal runs from the bracket that opens the name to the end of
/// the expression -- past the bracket that closes the name, past the brackets
/// that enclose it, through the items of a list and through the operators
/// that follow it. It ends at the end of the line when no bracket is open,
/// and the brace that opens the block of a construct is not a part of it.
fn the_end_of_the_expression_of_a_method_call(parser: &Parser, at: usize, blocks: usize) -> usize {
    let mut depth = the_brackets_that_are_open_before(parser, at).saturating_sub(blocks);
    let mut end = at;
    while end < parser.tokens.len() {
        let token = &parser.tokens[end];
        match token.kind {
            TokenKind::Eof => break,
            TokenKind::Newline => {
                if depth == 0 {
                    break;
                }
            }
            TokenKind::Op => match token.value.as_str() {
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "{" => {
                    if depth == 0 {
                        break;
                    }
                    depth += 1;
                }
                "(" | "[" => depth += 1,
                _ => {}
            },
            _ => {}
        }
        end += 1;
    }
    end
}

/// The length of the text that begins at a place of a line, with its quotes,
/// and the place where the text inside it ends.
///
/// The rules are the ones of the lexer of the v1: the quote that is doubled
/// inside a text escapes itself and both quotes stay in the source, and the
/// escape does not protect the quote -- the escape that comes right before
/// the quote that closes the text is dropped, and that quote closes it.
fn the_length_of_a_text_in_the_source(
    characters: &[char],
    at: usize,
    quote: char,
    escape: char,
) -> Option<(usize, usize)> {
    if characters.get(at) != Some(&quote) {
        return None;
    }
    let mut index = at + 1;
    let mut end_of_the_inner = index;
    while index < characters.len() {
        let character = characters[index];
        if character == quote {
            if quote == '"' && characters.get(index + 1) == Some(&quote) {
                index += 2;
                end_of_the_inner = index;
                continue;
            }
            return Some((index + 1 - at, end_of_the_inner));
        }
        if character == escape && index + 1 < characters.len() {
            if characters[index + 1] == quote {
                return Some((index + 2 - at, index));
            }
            index += 2;
            end_of_the_inner = index;
            continue;
        }
        index += 1;
        end_of_the_inner = index;
    }
    None
}

/// The text of a token the way the script wrote it, and the whitespace that
/// comes after it in its line.
fn the_piece_and_the_gap_of_a_token(parser: &Parser, at: usize) -> (String, String) {
    let token = &parser.tokens[at];
    let Some(line) = parser.lines.get(token.line.saturating_sub(1) as usize) else {
        return (the_source_of_a_token(parser, token), String::new());
    };
    let characters: Vec<char> = line.chars().collect();
    let start = (token.column as usize).saturating_sub(1);
    if start >= characters.len() {
        return (the_source_of_a_token(parser, token), String::new());
    }
    // The end of the token in its line: the token that comes after it when
    // that one is in the same line, and the end of the line without its
    // comment when it is not.
    let limit = match parser.tokens.get(at + 1) {
        Some(next) if next.line == token.line => (next.column as usize).saturating_sub(1),
        _ => {
            start
                + parser
                    .the_text_of_the_line_as_the_script_wrote_it(token.line, token.column)
                    .chars()
                    .count()
        }
    }
    .min(characters.len());
    if limit <= start {
        return (the_source_of_a_token(parser, token), String::new());
    }
    // Measured on the binary of v1.1.37.02: a text is written with the quote
    // that was written and with the escapes made -- the `"a""b"` stays
    // `"a""b"` and the `"`n"` is a linefeed.
    if token.kind == TokenKind::String {
        let quote = token.quote.unwrap_or('"');
        let escape = parser.the_escape_char_of_the_line(token.line);
        if let Some((length, end_of_the_inner)) =
            the_length_of_a_text_in_the_source(&characters, start, quote, escape)
        {
            let inner: String = characters[start + 1..end_of_the_inner].iter().collect();
            let piece = format!("{quote}{}{quote}", crate::v1::the_escapes_of_the_v1(&inner));
            let after: String = characters
                .get(start + length..limit)
                .unwrap_or(&[])
                .iter()
                .collect();
            return (piece, after);
        }
    }
    let raw = &characters[start..limit];
    let mut end_of_the_piece = raw.len();
    while end_of_the_piece > 0 && matches!(raw[end_of_the_piece - 1], ' ' | '\t') {
        end_of_the_piece -= 1;
    }
    (
        raw[..end_of_the_piece].iter().collect(),
        raw[end_of_the_piece..].iter().collect(),
    )
}

/// The source of the tokens that the refusal of a method call names.
///
/// Measured on the binary of v1.1.37.02 through the probe launcher: the text
/// keeps the spaces and the tabs that the script wrote, a line break and the
/// comment of a line are a space, and a text keeps its quote and carries the
/// escapes made.
fn the_source_of_the_refusal_of_a_method_call(parser: &Parser, start: usize, end: usize) -> String {
    let mut text = String::new();
    let mut gap: Option<(u32, String)> = None;
    for at in start..end.min(parser.tokens.len()) {
        let token = &parser.tokens[at];
        if token.kind == TokenKind::Newline {
            continue;
        }
        if let Some((line, after)) = gap.take() {
            if line == token.line {
                text.push_str(&after);
            } else {
                text.push(' ');
            }
        }
        let (piece, after) = the_piece_and_the_gap_of_a_token(parser, at);
        text.push_str(&piece);
        gap = Some((token.line, after));
    }
    text
}

/// The source of a line of the script.
///
/// v2 shows the line when it refuses a name or a bracket, and the line is
/// the one that the token is on.
fn the_source_of_the_line(parser: &Parser, line: u32) -> String {
    // Measured on the binary of v1.1.37.02: the rest of the line of a brace
    // that closes nothing is a statement of its own, and the text that a
    // refusal of it names is the rest of the line.
    let rest = parser
        .the_rest_of_the_line
        .filter(|(the_line, _)| *the_line == line);
    let Some(line_start) = parser.first_token_on_line(line) else {
        return String::new();
    };
    let start = match rest {
        Some((_, column)) => {
            let Some(offset) = parser.tokens[line_start..]
                .iter()
                .take_while(|token| token.line == line)
                .position(|token| token.column >= column)
            else {
                return String::new();
            };
            line_start + offset
        }
        None => line_start,
    };
    let mut end = start;
    while end < parser.tokens.len() && parser.tokens[end].line == line {
        end += 1;
    }
    the_source_of_the_tokens(parser, start, end)
        .trim_end()
        .to_string()
}

/// The line of the script, the way the script wrote it.
///
/// The tokens know whether a space came before them and not how many
/// spaces there were, and a name that the script builds is not a token at
/// all: the text of the tokens cannot say that the line was `%A%\%B%`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the line that the
/// refusal of the v1 names is the line of the script, with the spaces and
/// the percent signs of it.
fn the_raw_line_of_the_script(parser: &Parser, line: u32) -> String {
    parser
        .lines
        .get(line.saturating_sub(1) as usize)
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

/// Whether the comment flag begins at the place.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the comment flag of the
/// v1 is the semicolon, and the `#CommentFlag` of the v1 changes it for the
/// lines that follow it. The flag may be more than one character.
fn the_comment_flag_begins_at(characters: &[char], at: usize, flag: &str) -> bool {
    let letters: Vec<char> = flag.chars().collect();
    if letters.is_empty() || characters.len() < at + letters.len() {
        return false;
    }
    characters[at..at + letters.len()] == letters[..]
}

/// The text that the refusal of the brace that closes a block names.
///
/// Measured on the binary of v2.0.19: the text is the line
/// of the brace that closes the block, and when the brace that opens it is
/// in that line too, the text begins after it.
fn the_text_of_the_line_of_the_closing_brace(parser: &Parser, open: usize, close: usize) -> String {
    let line = parser.tokens[close].line;
    if parser.tokens[open].line != line {
        return the_source_of_the_line(parser, line);
    }
    let end = the_end_of_the_line_of(parser, open + 1);
    the_source_of_the_tokens(parser, open + 1, end)
}

/// Whether the token is a character that may not be in the script.
///
/// Measured on the binary of v2.0.19: the hash and the
/// semicolon are the two characters of v2 that are illegal where they are
/// not a directive and not a comment.
///
/// The backtick is the third one: the lexer takes it when the line carries
/// the name of a hotkey, and the parser refuses it when the line does not.
///
/// Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the
/// backslash is the fourth one: it is not a letter of a name of the v2, and
/// it is an illegal character in an expression: the `x := a\b` is refused
/// with "Illegal character in expression." and the text that begins at it.
///
/// The v1 has the backslash as a letter of a name: the `A\B := 1` is refused
/// with the name "A\B", and the `x := a\b` with the symbol that begins at
/// the backslash.
fn the_token_is_an_illegal_character(dialect: &dyn crate::dialect::Dialect, token: &Token) -> bool {
    token.kind == TokenKind::Op
        && (matches!(token.value.as_str(), "#" | ";" | "`")
            || (token.value == "\\" && !dialect.policy().lexer.the_backslash_is_a_letter_of_a_name))
}

/// The text that the refusal of an illegal character names.
///
/// Measured on the binary of v2.0.19: the text begins at the
/// character. The one that is an illegal character in an expression ends
/// where the expression ends: at the bracket that closes it, or at the end
/// of the line. The one that is a line that holds no action ends at the end
/// of the line.
fn the_text_of_the_illegal_character(parser: &Parser, at: usize, in_an_expression: bool) -> String {
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1
    // names the symbol that begins at the character: the `;c` of the
    // `x := 1;c`, and the `;c.` of the `x := 1;c.`.
    if in_an_expression && parser.dialect.the_illegal_character_names_the_symbol() {
        return the_symbol_that_begins_at(parser, at);
    }
    let end = if in_an_expression {
        the_end_of_the_expression_of_the_illegal_character(parser, at)
    } else {
        the_end_of_the_line_of(parser, at)
    };
    the_source_with_the_newlines_as_spaces(parser, at, end)
}

/// The column of the backslash of a name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of the v1 may
/// carry an escape, and the escape is expanded before the name is looked at:
/// the place of the backslash in the source is the one that the complaint of
/// the v1 names.
fn the_column_of_the_backslash(parser: &Parser, token: &Token) -> Option<u32> {
    let line = parser.lines.get(token.line as usize - 1)?;
    let characters: Vec<char> = line.chars().collect();
    let start = (token.column as usize).saturating_sub(1);
    let offset = characters
        .get(start..)?
        .iter()
        .position(|character| *character == '\\')?;
    Some(token.column + offset as u32)
}

/// The symbol that begins at the place.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// symbol of the v1 ends at the space and at the punctuation: the `;c` of
/// the `x := 1;c` is the symbol, and the `;` of the `x := 1;(c)` is one.
/// The point, the semicolon and the percent sign are a part of it.
fn the_symbol_that_begins_at(parser: &Parser, at: usize) -> String {
    let Some(token) = parser.tokens.get(at) else {
        return String::new();
    };
    if parser.lines.get(token.line as usize - 1).is_none() {
        return token.value.clone();
    }
    the_symbol_that_begins_at_the_column(parser, token.line, token.column)
}

/// The symbol that begins at the column of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the symbol of the v1
/// ends at the space and at the punctuation: the `;c` of the `x := 1;c` is
/// the symbol, and the `;` of the `x := 1;(c)` is one. The point, the
/// semicolon and the percent sign are a part of it.
fn the_symbol_that_begins_at_the_column(parser: &Parser, line: u32, column: u32) -> String {
    let Some(text) = parser.lines.get(line as usize - 1) else {
        return String::new();
    };
    let characters: Vec<char> = text.chars().collect();
    let start = (column as usize).saturating_sub(1);
    if start >= characters.len() {
        return String::new();
    }
    let mut end = start;
    while end < characters.len()
        && !crate::lexer::the_character_ends_the_symbol_of_the_v1(characters[end])
    {
        end += 1;
    }
    // The v1 names the symbol with its escapes resolved: the 'a`b' is
    // shown as 'a<backspace>', not with the raw backtick.
    let raw: String = characters[start..end].iter().collect();
    let mut out = String::new();
    let mut it = raw.chars();
    while let Some(c) = it.next() {
        if c == '`' {
            match it.next() {
                Some(n) => out.push(parser.dialect.the_escape_of_the_dialect(n)),
                None => out.push('`'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The symbol that begins at the backtick that the escape carries.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// backtick that the escape carries is an illegal character in an
/// expression, and the symbol that the complaint of the v1 names begins at
/// it: the `x := a``b` is the symbol "`b", and the `x := a``b.c` is the
/// symbol "`b.c".
fn the_symbol_of_the_escaped_backtick(parser: &Parser, at: usize) -> String {
    let Some(token) = parser.tokens.get(at) else {
        return String::new();
    };
    let Some(line) = parser.lines.get(token.line as usize - 1) else {
        return token.value.clone();
    };
    let characters: Vec<char> = line.chars().collect();
    let start = (token.column as usize).saturating_sub(1);
    // The first backtick of the word opens the escape, and the second one is
    // the character that the escape carries.
    let mut backticks = 0;
    let mut at_the_backtick = start;
    while at_the_backtick < characters.len() {
        if characters[at_the_backtick] == '`' {
            backticks += 1;
            if backticks == 2 {
                break;
            }
        }
        at_the_backtick += 1;
    }
    if backticks < 2 {
        return token.value.clone();
    }
    let mut end = at_the_backtick;
    while end < characters.len()
        && !crate::lexer::the_character_ends_the_symbol_of_the_v1(characters[end])
    {
        end += 1;
    }
    characters[at_the_backtick..end].iter().collect()
}

/// Whether the symbol begins with the quote that the dialect does not read.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// single quote is not a text in the v1, and the symbol that begins with it
/// is an illegal character in an expression.
fn the_symbol_begins_with_the_illegal_quote(token: &Token) -> bool {
    token.kind == TokenKind::Name && token.value.starts_with('\'')
}

/// Whether the name carries a percent sign.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the escape
/// that carries a percent sign makes the operand a text and not the name of a
/// variable: the `x := a`%b` is the text "a%b", and the script loads.
///
/// The name of a variable may not carry a percent sign: the `a`%b := 5` is
/// refused with "The following variable name contains an illegal character:"
/// and the name "a%b".
fn the_name_carries_a_percent_sign(name: &str) -> bool {
    name.contains('%')
}

/// The refusal of the name of a variable that is too long for the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 keeps the name of a variable
/// in a buffer of `MAX_VAR_NAME_LENGTH` characters -- `UCHAR_MAX - 2`, which
/// is 253 -- and the name of 254 characters is refused with "Variable name
/// too long." and the name. The name of 253 characters loads. The count is
/// the count of the units of UTF-16, the units that the v1 counts.
///
/// The v1 checks the length before it checks the letters of the name: the
/// `Sleep, <253 letters><backspace>` is refused with the length and not with
/// the illegal character of the name.
pub(crate) fn the_refusal_of_the_length_of_a_name(name: &str) -> Option<String> {
    if name.encode_utf16().count() > 253 {
        return Some(format!("Variable name too long.\n     Specifically: {name}"));
    }
    None
}

/// The place of the percent sign that opens the name of a variable.
///
/// Measured on the binary of v1.1.37.02: the escape of the v1 makes the
/// character that follows it a literal, and the percent sign that it carries
/// does not open the name of a variable.
fn the_place_of_the_percent_sign_that_opens(text: &str) -> Option<usize> {
    let mut index = 0;
    while index < text.len() {
        let character = text[index..].chars().next()?;
        if character == '`' {
            index += 1;
            if let Some(next) = text[index..].chars().next() {
                index += next.len_utf8();
            }
            continue;
        }
        if character == '%' {
            return Some(index);
        }
        index += character.len_utf8();
    }
    None
}

/// Whether an escape carries a percent sign before the percent sign that
/// closes the name.
///
/// Measured on the binary of v1.1.37.02: the v1 reads the name from the
/// percent sign that opens it to the first percent sign that comes after it,
/// and the percent sign that an escape carries is not one that closes it: it
/// is refused with "Invalid `%.".
fn the_escape_carries_a_percent_sign_before_the_end_of_the_name(text: &str) -> bool {
    let mut index = 0;
    while index < text.len() {
        let Some(character) = text[index..].chars().next() else {
            break;
        };
        if character == '`' {
            let next = text[index + 1..].chars().next();
            if next == Some('%') {
                return true;
            }
            index += 1;
            if let Some(next) = next {
                index += next.len_utf8();
            }
            continue;
        }
        if character == '%' {
            return false;
        }
        index += character.len_utf8();
    }
    false
}

/// The refusal of the names that the percent signs of an operand of the v1
/// hold.
///
/// Measured on the binary of v1.1.37.02 (`script.cpp`, `ParseDerefs`): the
/// v1 looks for every percent sign of the operand that is not carried by an
/// escape, and the name that the first one opens has to close. The name that
/// does not close is refused with "This parameter contains a variable name
/// missing its ending percent sign.", the percent sign that an escape
/// carries before the one that closes is refused with "Invalid `%." and the
/// name that is empty with "Empty variable reference (%%).". The name that
/// is too long is refused with "Variable name too long." -- the whole
/// operand is named, the percent signs of it included. The text that is named
/// has the escapes of the v1 read.
pub(crate) fn the_refusal_of_the_derefs_of_an_operand(text: &str) -> Option<String> {
    let expanded = crate::v1::the_escapes_of_the_v1(text);
    let mut rest = text;
    while let Some(at) = the_place_of_the_percent_sign_that_opens(rest) {
        let after = &rest[at + 1..];
        if the_escape_carries_a_percent_sign_before_the_end_of_the_name(after) {
            return Some(format!("Invalid `%.\n     Specifically: {expanded}"));
        }
        let Some(end) = the_place_of_the_percent_sign_that_opens(after) else {
            return Some(format!(
                "This parameter contains a variable name missing its ending percent sign.\n     Specifically: {expanded}"
            ));
        };
        if end == 0 {
            return Some(format!(
                "Empty variable reference (%%).\n     Specifically: {expanded}"
            ));
        }
        let name = crate::v1::the_escapes_of_the_v1(&after[..end]);
        if name.encode_utf16().count() > 253 {
            return Some(format!(
                "Variable name too long.\n     Specifically: {expanded}"
            ));
        }
        if !crate::v1::is_the_name_of_a_variable(&name) {
            return Some(crate::v1::the_refusal_of_the_name_that_carries_an_illegal_character(
                &name,
            ));
        }
        rest = &after[end + 1..];
    }
    None
}

/// The characters that end an operand inside an expression of the v1.
///
/// Measured in the source of v1.1.37.02 (`script.h`):
/// `EXPR_OPERAND_TERMINATORS_EX_DOT` is the space, the tab, the characters
/// of `EXPR_CORE` (`<>=/|^,:`), the symbols `*&~!()[]{}` and the `+-?`. The
/// point and the double quote are not a part of it.
const THE_CHARACTERS_THAT_END_AN_OPERAND: &[char] = &[
    ' ', '\t', '<', '>', '=', '/', '|', '^', ',', ':', '*', '&', '~', '!', '(', ')', '[', ']', '{',
    '}', '+', '-', '?',
];

/// The characters that make a parameter that wants a number an expression for
/// certain.
///
/// Measured in the source of v1.1.37.02 (`script.h`): `EXPR_TELLTALES` is the
/// space, the tab, the characters of `EXPR_CORE` (`<>=/|^,:`), the symbols
/// `*&~!()[]{}` and the double quote. The point and the `+-?` are not a part
/// of it.
const THE_CHARACTERS_THAT_MAKE_AN_EXPRESSION: &[char] = &[
    ' ', '\t', '<', '>', '=', '/', '|', '^', ',', ':', '*', '&', '~', '!', '(', ')', '[', ']', '{',
    '}', '"',
];

/// Whether the v1 reads the text of a parameter that wants a number as an
/// expression.
///
/// Measured in the source of v1.1.37.02 (`script.cpp`, `AddLine` and
/// `LegacyArgIsExpression`): the text that carries one of the telltales is an
/// expression for certain. The text that carries none of them is an expression
/// unless it is a single deref that is followed by nothing or by a pure number
/// -- the `Sleep, %a-b%` is not an expression and the whole parameter is the
/// name `a-b` that the percent signs hold, and the `Sleep, %y%000` is not one
/// either. The `Sleep, a.b%c` is an expression: the text does not begin with
/// the percent sign of a deref.
fn the_v1_reads_the_text_as_an_expression(text: &str) -> bool {
    if text
        .chars()
        .any(|character| THE_CHARACTERS_THAT_MAKE_AN_EXPRESSION.contains(&character))
    {
        return true;
    }
    let rest = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text);
    if the_place_of_the_percent_sign_that_opens(rest) != Some(0) {
        return true;
    }
    let after = &rest[1..];
    let Some(end) = the_place_of_the_percent_sign_that_opens(after) else {
        return true;
    };
    let tail = &after[end + 1..];
    // The text that is a single deref that is followed by nothing or by a pure
    // number is the one that is not an expression.
    !(tail.is_empty() || the_text_is_a_pure_number(tail))
}

/// The refusal of the first operand of a text that the v1 reads as an
/// expression.
///
/// Measured on the binary of v1.1.37.02 (`script.cpp`, the conversion of an
/// argument into an expression): the v1 looks at the operands of the text one
/// after the other, and each operand is looked at in one order -- the illegal
/// character of it (`'\;\``), then the point that a percent sign follows,
/// then the names that its percent signs hold. The first operand that is
/// refused is the one that is reported: the `Sleep, a.b%c d`e` is refused
/// with the point of the first operand, and the `Sleep, a%b c.d%e` with the
/// percent sign of the first one.
///
/// The operand that is a text between the double quotes is a literal and is
/// not looked at: the `Sleep, "a.b%c"` and the `Sleep, "a`b"` are scripts
/// that load.
///
/// The operand that carries an illegal character answers nothing here: the
/// complaint of the character is made by the checks of the tokens.
pub(crate) fn the_refusal_of_the_operands_of_an_expression(text: &str) -> Option<String> {
    let characters: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    while index < characters.len() {
        while index < characters.len() && THE_CHARACTERS_THAT_END_AN_OPERAND.contains(&characters[index])
        {
            index += 1;
        }
        if index >= characters.len() {
            break;
        }
        let begin = index;
        if characters[begin] == '"' {
            index += 1;
            let mut closed = false;
            while index < characters.len() {
                if characters[index] == '"' {
                    if index + 1 < characters.len() && characters[index + 1] == '"' {
                        index += 2;
                        continue;
                    }
                    if index + 2 < characters.len()
                        && characters[index + 1] == '`'
                        && characters[index + 2] == '"'
                    {
                        index += 3;
                        continue;
                    }
                    index += 1;
                    closed = true;
                    break;
                }
                if characters[index] == '`'
                    && index + 1 < characters.len()
                    && characters[index + 1] == '"'
                {
                    index += 1;
                    continue;
                }
                index += 1;
            }
            if closed {
                continue;
            }
            index = begin + 1;
        } else {
            index += 1;
        }
        while index < characters.len() && !THE_CHARACTERS_THAT_END_AN_OPERAND.contains(&characters[index])
        {
            index += 1;
        }
        let operand: String = characters[begin..index].iter().collect();
        if operand.starts_with('"') && operand.ends_with('"') && operand.chars().count() > 1 {
            continue;
        }
        // The illegal character is looked for in the text that the escapes
        // made: the backtick that an escape carries is one of them -- the
        // `Sleep, a``b` is refused with the character --, and the backspace
        // that the `` `b `` makes is not one.
        if crate::v1::the_escapes_of_the_v1(&operand).contains(['\'', '\\', ';', '`']) {
            return None;
        }
        if let Some(point) = operand.find('.') {
            let from_the_point = &operand[point..];
            if from_the_point.contains('%') {
                return crate::v1::the_refusal_of_the_point_of_an_operand(
                    &crate::v1::the_escapes_of_the_v1(from_the_point),
                );
            }
        }
        if let Some(refusal) = the_refusal_of_the_derefs_of_an_operand(&operand) {
            return Some(refusal);
        }
        // The operand that holds no percent sign and is not a number is the
        // name of a variable, and the v1 checks it before it looks at the
        // operand that comes next: the `Sleep, a`b %c`d` is refused with the
        // name "a<backspace>" and not with the percent sign of the second
        // operand. The complaint of the name is made by the checks of the
        // tokens, so nothing is answered here.
        if the_place_of_the_percent_sign_that_opens(&operand).is_none()
            && !the_text_is_a_pure_number(&operand)
            && !crate::v1::is_the_name_of_a_variable(&crate::v1::the_escapes_of_the_v1(&operand))
        {
            return None;
        }
    }
    None
}

/// The end of the expression that holds an illegal character.
///
/// The bracket that is open where the character is, and the bracket that
/// closes it, are the ends of the expression.
fn the_end_of_the_expression_of_the_illegal_character(parser: &Parser, at: usize) -> usize {
    let mut depth = 0usize;
    let mut open = None;
    for index in (0..at).rev() {
        let token = &parser.tokens[index];
        if token.kind != TokenKind::Op {
            continue;
        }
        match token.value.as_str() {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" => {
                if depth == 0 {
                    open = Some(index);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let Some(open) = open else {
        return the_end_of_the_line_of(parser, at);
    };
    let mut depth = 0usize;
    for (index, token) in parser.tokens.iter().enumerate().skip(open) {
        if token.kind != TokenKind::Op {
            continue;
        }
        match token.value.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    the_end_of_the_line_of(parser, at)
}

/// Whether the token is a bracket.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// names the bracket that is not wanted and nothing else: the `x := )` is an
/// "Unexpected ")" and the line of the script is not under it.
fn the_token_is_a_bracket(token: &Token) -> bool {
    token.kind == TokenKind::Op && matches!(token.value.as_str(), "(" | ")" | "[" | "]" | "{" | "}")
}

/// Whether the token is the operator of two values.
///
/// Measured on the binary of v2.0.19: a line that begins
/// with one of them continues the line before it.
fn the_token_is_an_operator(token: &Token) -> bool {
    if token.kind == TokenKind::Op {
        return matches!(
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
                // Measured on the binary of v2.0.19: the line
                // that begins with the question or with the concat continues
                // the line above.
                | "?"
                | "."
                // Measured on the binary of v1.1.37.02: the line that begins
                // with a comma continues the line above: the `Static a := 1`
                // and `, b := 2` on the next line are one declaration.
                | ","
        );
    }
    if token.kind == TokenKind::Keyword {
        return matches!(token.value.to_lowercase().as_str(), "and" | "or" | "is");
    }
    false
}

/// Whether the number is a float: it has a point in it.
///
/// Measured on the binary of v2.0.19: the name of a property
/// may be a number, and the number that is a float is not a name.
fn the_number_is_a_float(token: &Token) -> bool {
    token.value.contains('.')
}

/// The name that v2 reads when it begins with a number.
///
/// The name stops at the point, because a point is not part of a name.
fn the_name_that_begins_with_a_number(token: &Token) -> &str {
    token.value.split('.').next().unwrap_or(&token.value)
}

/// Validate that no `return`, `break`, `continue`, or `goto` inside a `finally`
/// block exits the `finally` block (matching AutoHotkey v1/v2/v2.1 load-time error
/// `"Jumps cannot exit a FINALLY block."`). Loops defined inside `finally` may
/// break/continue locally, and labels defined inside `finally` may be `goto` targets.
fn validate_no_jumps_exiting_finally(finally: &[Node]) -> Result<(), SyntaxError> {
    let inner_labels: Vec<String> = the_labels_of_a_scope(finally)
        .into_iter()
        .map(|(name, _)| name.to_lowercase())
        .collect();
    validate_finally_block(finally, 0, &inner_labels)
}

fn validate_finally_block(
    stmts: &[Node],
    loop_depth: u32,
    inner_labels: &[String],
) -> Result<(), SyntaxError> {
    let jump_err = |line: u32| SyntaxError {
        message: "Jumps cannot exit a FINALLY block.".to_string(),
        line,
        column: 1,
    };
    for stmt in stmts {
        match stmt {
            Node::Return { line, .. } => return Err(jump_err(*line)),
            Node::Break { line, level } | Node::Continue { line, level } => {
                if *level > loop_depth {
                    return Err(jump_err(*line));
                }
            }
            Node::Goto { name, line } => {
                if !inner_labels.iter().any(|l| l == &name.to_lowercase()) {
                    return Err(jump_err(*line));
                }
            }
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    validate_finally_block(&branch.body, loop_depth, inner_labels)?;
                }
                validate_finally_block(otherwise, loop_depth, inner_labels)?;
            }
            Node::LegacyIf(li) => {
                validate_finally_block(&li.body, loop_depth, inner_labels)?;
                validate_finally_block(&li.otherwise, loop_depth, inner_labels)?;
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    validate_finally_block(&case.body, loop_depth, inner_labels)?;
                }
            }
            Node::While(w) => {
                validate_finally_block(&w.body, loop_depth + 1, inner_labels)?;
                if let Some(otherwise) = &w.otherwise {
                    validate_finally_block(otherwise, loop_depth, inner_labels)?;
                }
            }
            Node::Loop(l) => {
                validate_finally_block(&l.body, loop_depth + 1, inner_labels)?;
                if let Some(otherwise) = &l.otherwise {
                    validate_finally_block(otherwise, loop_depth, inner_labels)?;
                }
            }
            Node::For(f) => {
                validate_finally_block(&f.body, loop_depth + 1, inner_labels)?;
                if let Some(otherwise) = &f.otherwise {
                    validate_finally_block(otherwise, loop_depth, inner_labels)?;
                }
            }
            Node::Try(t) => {
                validate_finally_block(&t.body, loop_depth, inner_labels)?;
                for catch in &t.catches {
                    validate_finally_block(&catch.body, loop_depth, inner_labels)?;
                }
                validate_finally_block(&t.otherwise, loop_depth, inner_labels)?;
                validate_finally_block(&t.finally, loop_depth, inner_labels)?;
            }
            // Nested functions/classes/lambdas establish their own return scope.
            _ => {}
        }
    }
    Ok(())
}

/// The labels of a scope, the way the script wrote them.
///
/// The labels of the blocks of the scope are the labels of the scope, and
/// the body of a function that is written inside the scope belongs to that
/// function and not to the scope around it.
fn the_labels_of_a_scope(body: &[Node]) -> Vec<(String, u32)> {
    let mut labels = Vec::new();
    collect_the_labels_of_a_scope(body, &mut labels);
    labels
}

/// The labels of the blocks of a scope.
fn collect_the_labels_of_a_scope(body: &[Node], labels: &mut Vec<(String, u32)>) {
    for statement in body {
        match statement {
            Node::Label { name, line } => labels.push((name.clone(), *line)),
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    collect_the_labels_of_a_scope(&branch.body, labels);
                }
                collect_the_labels_of_a_scope(otherwise, labels);
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    collect_the_labels_of_a_scope(&case.body, labels);
                }
            }
            Node::While(w) => {
                collect_the_labels_of_a_scope(&w.body, labels);
                if let Some(otherwise) = &w.otherwise {
                    collect_the_labels_of_a_scope(otherwise, labels);
                }
            }
            Node::Loop(l) => {
                collect_the_labels_of_a_scope(&l.body, labels);
                if let Some(otherwise) = &l.otherwise {
                    collect_the_labels_of_a_scope(otherwise, labels);
                }
            }
            Node::For(f) => {
                collect_the_labels_of_a_scope(&f.body, labels);
                if let Some(otherwise) = &f.otherwise {
                    collect_the_labels_of_a_scope(otherwise, labels);
                }
            }
            Node::Try(t) => {
                collect_the_labels_of_a_scope(&t.body, labels);
                for catch in &t.catches {
                    collect_the_labels_of_a_scope(&catch.body, labels);
                }
                collect_the_labels_of_a_scope(&t.otherwise, labels);
                collect_the_labels_of_a_scope(&t.finally, labels);
            }
            // The body of a hotkey of the v1 is of the scope that carries it.
            Node::HotkeyDefinition { body, .. } => collect_the_labels_of_a_scope(body, labels),
            _ => {}
        }
    }
}

/// A block of the script, and the function that it is the body of.
///
/// Measured on the binary of v1.1.37.02: the label of a block
/// is not the target of a jump that the block does not enclose, and the body
/// of a function is a block of its own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TheBlock {
    /// The id of the block: it tells it from the others.
    pub(crate) id: u32,
    /// Whether the block is the body of a function.
    pub(crate) function: bool,
}

/// The labels of the script and the gotos of the script, with the chain of
/// the blocks that enclose each of them.
///
/// Measured on the binary of v1.1.37.02: the chain of the
/// blocks tells the block of a label, and the jump may not enter a block that
/// does not enclose it, and the jump of a function may not leave the
/// function.
struct TheNamesOfTheScript {
    /// The labels of the script, with the chain of the blocks of each.
    labels: Vec<(String, Vec<TheBlock>)>,
    /// The gotos of the script, with the chain of the blocks of each.
    gotos: Vec<(String, u32, Vec<TheBlock>)>,
    /// The gosubs of the script, with the chain of the blocks of each.
    ///
    /// Measured on the binary of v1.1.37.02: the label that a `gosub` names
    /// and that is not there is refused when the script loads, the way the one
    /// of a `goto` is -- but a `gosub` may leave the function it is in, and a
    /// `goto` may not.
    gosubs: Vec<(String, u32, Vec<TheBlock>)>,
    /// The id of the next block.
    next: u32,
}

impl TheNamesOfTheScript {
    /// The names of a scope of the script.
    fn collect(&mut self, body: &[Node], chain: &mut Vec<TheBlock>) {
        for statement in body {
            match statement {
                Node::Label { name, .. } => self.labels.push((name.clone(), chain.clone())),
                Node::Goto { name, line } => self.gotos.push((name.clone(), *line, chain.clone())),
                // Measured on the binary of v1.1.37.02: the label that a
                // `gosub` names and that is not there is refused when the
                // script loads, the way the one of a `goto` is.
                Node::Gosub { name, line } => {
                    self.gosubs.push((name.clone(), *line, chain.clone()))
                }
                Node::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for branch in branches {
                        self.collect_in_a_block(&branch.body, chain, false);
                    }
                    self.collect_in_a_block(otherwise, chain, false);
                }
                Node::Switch { cases, .. } => {
                    let block = TheBlock {
                        id: self.next,
                        function: false,
                    };
                    self.next += 1;
                    chain.push(block);
                    for case in cases {
                        self.collect(&case.body, chain);
                    }
                    chain.pop();
                }
                Node::While(w) => {
                    self.collect_in_a_block(&w.body, chain, false);
                    if let Some(otherwise) = &w.otherwise {
                        self.collect_in_a_block(otherwise, chain, false);
                    }
                }
                Node::Loop(l) => {
                    self.collect_in_a_block(&l.body, chain, false);
                    if let Some(otherwise) = &l.otherwise {
                        self.collect_in_a_block(otherwise, chain, false);
                    }
                }
                Node::For(f) => {
                    self.collect_in_a_block(&f.body, chain, false);
                    if let Some(otherwise) = &f.otherwise {
                        self.collect_in_a_block(otherwise, chain, false);
                    }
                }
                Node::Try(t) => {
                    self.collect_in_a_block(&t.body, chain, false);
                    for catch in &t.catches {
                        self.collect_in_a_block(&catch.body, chain, false);
                    }
                    self.collect_in_a_block(&t.otherwise, chain, false);
                    self.collect_in_a_block(&t.finally, chain, false);
                }
                Node::Block { body, .. } => self.collect_in_a_block(body, chain, false),
                // The body of a hotkey of the v1 is of the scope that carries
                // it: the hotkey is not a block, and a jump may leave it.
                //
                // Measured on the binary of v1.1.37.02: the hotkey of the v1
                // is a label of the script, and the name of it is the name of
                // the hotkey: the `Goto, f` finds the `f::`, and the `Goto,
                // f::` finds nothing.
                Node::HotkeyDefinition { name, body, .. } => {
                    self.labels.push((name.clone(), chain.clone()));
                    self.collect(body, chain);
                }
                Node::LegacyIf(li) => {
                    self.collect_in_a_block(&li.body, chain, false);
                    self.collect_in_a_block(&li.otherwise, chain, false);
                }
                Node::FunctionDef(fd) => self.collect_in_a_block(&fd.body, chain, true),
                Node::ClassDef(cd) => {
                    for method in &cd.methods {
                        self.collect_in_a_block(&method.body, chain, true);
                    }
                }
                Node::LegacyCall {
                    name, parameters, ..
                } if name == "hotstring" => {
                    if let Some(crate::ast::LegacyParameter::Text(text)) = parameters.first()
                        && let Some(label) = v1_hotstring_trigger_label(text)
                    {
                        self.labels.push((label.to_string(), chain.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    /// The names of a block of the script.
    fn collect_in_a_block(&mut self, body: &[Node], chain: &mut Vec<TheBlock>, function: bool) {
        let block = TheBlock {
            id: self.next,
            function,
        };
        self.next += 1;
        chain.push(block);
        self.collect(body, chain);
        chain.pop();
    }
}

/// Extract the trigger label of a v1 hotstring up to its closing `::` (e.g. `::pass` or `:*:np`).
fn v1_hotstring_trigger_label(text: &str) -> Option<&str> {
    if let Some(after) = text.strip_prefix("::") {
        let rel = after.find("::")?;
        return Some(&text[..2 + rel]);
    }
    let opt_colon = text.get(1..)?.find(':')? + 1;
    let rel = text.get(opt_colon + 1..)?.find("::")?;
    Some(&text[..opt_colon + 1 + rel])
}

/// The names of the script, the way the script wrote them.
///
/// Measured on the binary of v1.1.37.02: the labels and the
/// gotos of the script are gathered with the chain of the blocks that
/// enclose each of them.
fn the_names_of_the_script(body: &[Node]) -> TheNamesOfTheScript {
    let mut names = TheNamesOfTheScript {
        labels: Vec::new(),
        gotos: Vec::new(),
        gosubs: Vec::new(),
        next: 0,
    };
    let mut chain = Vec::new();
    names.collect(body, &mut chain);
    names
}

/// The bodies of the hotkeys of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the body
/// of a hotkey is the code that comes after it, and the `return` of it is
/// what ends it. The body of a hotkey that is written in one line is the
/// command of the line, and the code that comes after it does not belong to
/// it.
///
/// The body is not a block: a jump of it may leave it, and the labels of it
/// are the labels of the scope that carries it.
fn the_bodies_of_the_hotkeys(statements: Vec<Node>) -> Vec<Node> {
    let mut acc: Vec<Node> = Vec::with_capacity(statements.len());
    for statement in statements.into_iter().rev() {
        match statement {
            Node::HotkeyDefinition {
                name,
                line,
                body,
                on_the_line,
            } => {
                if on_the_line {
                    // The action of the hotkey is the command of the line,
                    // and the code that comes after it does not belong to
                    // it.
                    acc.push(Node::HotkeyDefinition {
                        name,
                        body,
                        on_the_line,
                        line,
                    });
                } else {
                    // The body of the hotkey is the code that comes after it,
                    // and the code of the next hotkey is part of it.
                    acc.reverse();
                    let body = core::mem::take(&mut acc);
                    acc.push(Node::HotkeyDefinition {
                        name,
                        body,
                        on_the_line,
                        line,
                    });
                }
            }
            other => acc.push(other),
        }
    }
    acc.reverse();
    acc
}

/// The first word of the action of a command, and the text that comes after
/// it.
///
/// Measured on the binary of v1.1.37.02: the name of the command of the
/// action is the first word of it, and the text that comes after it is the
/// parameter of the command: the `IfEqual, 1, 1, goto Foo` jumps to the label
/// "Foo", and the `IfEqual, 1, 1, break` runs the break.
fn the_first_word_of_an_action(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    match text.find(char::is_whitespace) {
        Some(at) => (&text[..at], text[at..].trim_start()),
        None => (text, ""),
    }
}

/// The gotos of a scope, the way the script wrote them.
///
/// The gotos of the blocks of the scope are the gotos of the scope, and the
/// body of a function that is written inside the scope belongs to that
/// function and not to the scope around it.
fn the_gotos_of_a_scope(body: &[Node]) -> Vec<(String, u32)> {    let mut gotos = Vec::new();
    collect_the_gotos_of_a_scope(body, &mut gotos);
    gotos
}

/// The gotos of the blocks of a scope.
fn collect_the_gotos_of_a_scope(body: &[Node], gotos: &mut Vec<(String, u32)>) {
    for statement in body {
        match statement {
            Node::Goto { name, line } => gotos.push((name.clone(), *line)),
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    collect_the_gotos_of_a_scope(&branch.body, gotos);
                }
                collect_the_gotos_of_a_scope(otherwise, gotos);
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    collect_the_gotos_of_a_scope(&case.body, gotos);
                }
            }
            Node::While(w) => {
                collect_the_gotos_of_a_scope(&w.body, gotos);
                if let Some(otherwise) = &w.otherwise {
                    collect_the_gotos_of_a_scope(otherwise, gotos);
                }
            }
            Node::Loop(l) => {
                collect_the_gotos_of_a_scope(&l.body, gotos);
                if let Some(otherwise) = &l.otherwise {
                    collect_the_gotos_of_a_scope(otherwise, gotos);
                }
            }
            Node::For(f) => {
                collect_the_gotos_of_a_scope(&f.body, gotos);
                if let Some(otherwise) = &f.otherwise {
                    collect_the_gotos_of_a_scope(otherwise, gotos);
                }
            }
            Node::Try(t) => {
                collect_the_gotos_of_a_scope(&t.body, gotos);
                for catch in &t.catches {
                    collect_the_gotos_of_a_scope(&catch.body, gotos);
                }
                collect_the_gotos_of_a_scope(&t.otherwise, gotos);
                collect_the_gotos_of_a_scope(&t.finally, gotos);
            }
            // The body of a hotkey of the v1 is of the scope that carries it.
            Node::HotkeyDefinition { body, .. } => collect_the_gotos_of_a_scope(body, gotos),
            // The action of a command of the v1 that has a body is the body
            // of the command, and the jump of it is a jump of the script.
            Node::LegacyIf(li) => {
                collect_the_gotos_of_a_scope(&li.body, gotos);
                collect_the_gotos_of_a_scope(&li.otherwise, gotos);
            }
            _ => {}
        }
    }
}

/// The name of a label, when the tokens before the colon are one.
///
/// Measured on the binary of v2.0.19: the name of a label
/// is of letters, of digits and of the underscore, and it may begin with
/// a digit: `1abc:` is a label. A name with a dash or with a dot is not
/// a label, and a name with a space is not one either.
///
/// Measured on the binary of the v2.0.33: the name of a label carries any
/// character that is not ASCII: the `_1★a★b★c:` is a label that the
/// official loads. The upstream says the same in its
/// `IS_IDENTIFIER_CHAR`: a character above the ASCII is one.
///
/// Measured on the binary of v1.1.37.02: the name of a label of the v1 is
/// the text that comes before the colon, and it may carry any character
/// but a space and a comma: the `Init$Vars:` and the `MyFunc():` are labels
/// that the official loads.
fn the_name_of_a_label(tokens: &[Token], may_carry_any_character: bool) -> Option<String> {
    let mut name = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 && token.spaced {
            return None;
        }
        if may_carry_any_character {
            // The comma is the separator of the parameters of a command of
            // the v1, and the `a,b:` holds no action.
            if token.kind == TokenKind::Op && token.value == "," {
                return None;
            }
        } else {
            match token.kind {
                TokenKind::Name | TokenKind::Number => {}
                TokenKind::Keyword
                    if !matches!(
                        token.value.to_lowercase().as_str(),
                        "if" | "while"
                            | "for"
                            | "loop"
                            | "switch"
                            | "try"
                            | "catch"
                            | "finally"
                            | "else"
                    ) => {}
                _ => return None,
            }
            if !token
                .value
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter >= '\u{80}')
            {
                return None;
            }
        }
        name.push_str(&token.value);
    }
    if name.is_empty() {
        return None;
    }
    Some(name)
}

/// The name of a property of the literal of an object of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// is the text that is written until the colon, and the quotes of a text are
/// not part of it: the `{"b": 1}` has the property "b".
fn the_name_of_a_property_of_the_v1(parser: &Parser, start: usize, end: usize) -> String {
    let mut text = String::new();
    for token in parser.tokens.get(start..end).unwrap_or(&[]) {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&token.value);
    }
    text.trim().to_string()
}

/// Whether the key of a property of the literal of an object of the v1 is a
/// name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the key is
/// the name when it is one, and the value of the expression when it is not:
/// the `{b: 1}` has the property "b" whatever the value of `b` is, and the
/// `{(b): 1}` has the property of the value of `b`.
fn the_key_of_a_property_of_the_v1_is_a_name(parser: &Parser, start: usize, end: usize) -> bool {
    let tokens = parser.tokens.get(start..end).unwrap_or(&[]);
    tokens.len() == 1 && tokens[0].kind == TokenKind::Name
}

/// The text of the tokens of a range, the way the script wrote them.
fn the_text_of_the_tokens(parser: &Parser, start: usize, end: usize) -> String {
    let mut text = String::new();
    for token in parser.tokens.get(start..end).unwrap_or(&[]) {
        if !text.is_empty() {
            text.push(' ');
        }
        if token.kind == TokenKind::String {
            text.push('"');
            text.push_str(&token.value);
            text.push('"');
        } else {
            text.push_str(&token.value);
        }
    }
    text
}

#[derive(Default)]
struct DeclCheckState {
    has_bare_local: bool,
    has_named_global: bool,
    has_named_local: bool,
}

/// The declarations of a body, and the bare `global` that is not the mode.
///
/// The mode of a function is the bare `global` of its first line, and v2
/// refuses any other one. The names of the declarations are read when the
/// script is read: a declaration inside a block takes effect for the whole
/// function.
pub(crate) fn the_declarations_of_a_body(
    body: &[Node],
    dialect: &dyn crate::dialect::Dialect,
) -> Result<Declarations, SyntaxError> {
    let mut declarations = Declarations::default();
    let mut state = DeclCheckState::default();
    let mut first = true;
    let mut force_local_just_set = false;
    for statement in body {
        // The mode is the bare `global` of the first line.
        if first {
            first = false;
            if let Node::Declare {
                scope: DeclareKind::Global,
                names,
                ..
            } = statement
                && names.is_empty() {
                    declarations.assume_global = true;
                    continue;
                }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 accepts the `local` alone and the `static` alone when
            // they are the first statement of the body of the function, and
            // a bare `local` may be immediately followed by a bare `static`
            // (force-local with assume-static mode).
            if let Node::Declare { scope, names, .. } = statement
                && names.is_empty() && dialect.the_declaration_with_no_name_is_the_first_statement()
                {
                    if *scope == DeclareKind::Local {
                        force_local_just_set = true;
                        state.has_bare_local = true;
                    } else if *scope == DeclareKind::Static {
                        declarations.assume_static = true;
                    }
                    continue;
                }
            // Measured on official AHK v1.1.37.02: named `static` declarations
            // at the start of a function (e.g. `static Offset := -1`) do not
            // prevent a following bare `global` assume-global declaration.
            if dialect.is_the_v1()
                && let Node::Declare {
                    scope: DeclareKind::Static,
                    names,
                    ..
                } = statement
                && !names.is_empty()
            {
                first = true;
            }
        } else if force_local_just_set {
            force_local_just_set = false;
            if let Node::Declare {
                scope: DeclareKind::Static,
                names,
                ..
            } = statement
                && names.is_empty() && dialect.the_declaration_with_no_name_is_the_first_statement()
                {
                    declarations.assume_static = true;
                    continue;
                }
        }
        the_declarations_of_a_statement(statement, &mut declarations, &mut state, dialect)?;
    }
    if declarations.assume_static {
        for name in crate::warnings::the_written_names_of_a_body(body) {
            let key = name.to_lowercase();
            if !declarations.globals.contains(&key)
                && !declarations.locals.contains(&key)
                && !declarations.statics.contains(&key)
                && !crate::variables::is_built_in(&key)
            {
                declarations.statics.insert(key);
            }
        }
    } else if !declarations.assume_global && !dialect.is_the_v1() {
        for name in crate::warnings::the_written_names_of_a_body(body) {
            let key = name.to_lowercase();
            if !declarations.globals.contains(&key)
                && !declarations.locals.contains(&key)
                && !declarations.statics.contains(&key)
                && !crate::variables::is_built_in(&key)
            {
                declarations.implicit_locals.insert(key);
            }
        }
    }
    Ok(declarations)
}

/// The declarations of a statement, and the bare `global` that is refused.
fn the_declarations_of_a_statement(
    statement: &Node,
    declarations: &mut Declarations,
    state: &mut DeclCheckState,
    dialect: &dyn crate::dialect::Dialect,
) -> Result<(), SyntaxError> {
    match statement {
        Node::Declare {
            scope: kind,
            names,
            line,
        } => {
            if *kind == DeclareKind::Global && names.is_empty() {
                // A bare `global` that is not the mode of the function.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 says that the line holds no action.
                return Err(SyntaxError {
                    message: dialect.the_message_of_the_refused_declaration("global"),
                    line: *line,
                    column: 1,
                });
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 refuses the declaration that has no name when it is
            // not the first statement of the body of the function: the
            // `local` alone and the `static` alone.
            if names.is_empty() && dialect.the_declaration_with_no_name_is_the_first_statement() {
                return Err(SyntaxError {
                    message: dialect.the_message_of_the_refused_declaration(kind.word()),
                    line: *line,
                    column: 1,
                });
            }
            if *kind == DeclareKind::Static && names.is_empty() {
                declarations.assume_static = true;
            }
            if dialect.is_the_v1() && !names.is_empty() {
                match kind {
                    DeclareKind::Local => {
                        if state.has_named_global
                            && !declarations.assume_global
                            && !declarations.assume_static
                            && !state.has_bare_local
                        {
                            return Err(SyntaxError {
                                message: format!(
                                    "Local variables must not be declared in this function.\n     Specifically: local {}",
                                    names[0].text
                                ),
                                line: *line,
                                column: 1,
                            });
                        }
                        state.has_named_local = true;
                    }
                    DeclareKind::Global => {
                        if state.has_named_local
                            && !declarations.assume_global
                            && !declarations.assume_static
                            && !state.has_bare_local
                        {
                            return Err(SyntaxError {
                                message: format!(
                                    "Global variables must not be declared in this function.\n     Specifically: global {}",
                                    names[0].text
                                ),
                                line: *line,
                                column: 1,
                            });
                        }
                        state.has_named_global = true;
                    }
                    DeclareKind::Static => {}
                }
            }
            for declared in names {
                let key = declared.name.to_lowercase();
                if !dialect.is_the_v1() {
                    let existing =
                        if *kind != DeclareKind::Global && declarations.globals.contains(&key) {
                            Some("global")
                        } else if *kind != DeclareKind::Local && declarations.locals.contains(&key)
                        {
                            Some("local")
                        } else if *kind != DeclareKind::Static
                            && declarations.statics.contains(&key)
                        {
                            Some("static")
                        } else {
                            None
                        };
                    if let Some(existing) = existing {
                        let message = if dialect.policy().runtime.is_the_h {
                            format!(
                                "This {} declaration conflicts with an existing {existing}.\n     Specifically: {}",
                                kind.word(),
                                declared.name
                            )
                        } else {
                            format!(
                                "This {} variable declaration conflicts with an existing {existing} variable.\n     Specifically: {}",
                                kind.word(),
                                declared.name
                            )
                        };
                        return Err(SyntaxError {
                            message,
                            line: *line,
                            column: 1,
                        });
                    }
                } else {
                    let conflicts = (*kind == DeclareKind::Static
                        && (declarations.statics.contains(&key)
                            || declarations.locals.contains(&key)
                            || declarations.globals.contains(&key)))
                        || (*kind != DeclareKind::Static && declarations.statics.contains(&key));
                    if conflicts {
                        return Err(SyntaxError {
                            message: format!(
                                "Duplicate declaration.\n     Specifically: {}",
                                declared.text
                            ),
                            line: *line,
                            column: 1,
                        });
                    }
                }
                match kind {
                    DeclareKind::Global => {
                        declarations.globals.insert(key);
                    }
                    DeclareKind::Local => {
                        declarations.locals.insert(key);
                    }
                    // The static lives in the storage of the function, and
                    // the name is one of them for the whole function.
                    DeclareKind::Static => {
                        declarations.statics.insert(key);
                    }
                }
            }
        }
        Node::If {
            branches,
            otherwise,
            ..
        } => {
            for branch in branches {
                the_declarations_of_a_body_of(&branch.body, declarations, state, dialect)?;
            }
            the_declarations_of_a_body_of(otherwise, declarations, state, dialect)?;
        }
        Node::Switch { cases, .. } => {
            for case in cases {
                the_declarations_of_a_body_of(&case.body, declarations, state, dialect)?;
            }
        }
        Node::While(w) => {
            the_declarations_of_a_body_of(&w.body, declarations, state, dialect)?;
            if let Some(otherwise) = &w.otherwise {
                the_declarations_of_a_body_of(otherwise, declarations, state, dialect)?;
            }
        }
        Node::Loop(l) => {
            the_declarations_of_a_body_of(&l.body, declarations, state, dialect)?;
            if let Some(otherwise) = &l.otherwise {
                the_declarations_of_a_body_of(otherwise, declarations, state, dialect)?;
            }
        }
        Node::For(f) => {
            the_declarations_of_a_body_of(&f.body, declarations, state, dialect)?;
            if let Some(otherwise) = &f.otherwise {
                the_declarations_of_a_body_of(otherwise, declarations, state, dialect)?;
            }
        }
        Node::Try(t) => {
            the_declarations_of_a_body_of(&t.body, declarations, state, dialect)?;
            for catch in &t.catches {
                the_declarations_of_a_body_of(&catch.body, declarations, state, dialect)?;
            }
            the_declarations_of_a_body_of(&t.otherwise, declarations, state, dialect)?;
            the_declarations_of_a_body_of(&t.finally, declarations, state, dialect)?;
        }
        _ => {}
    }
    Ok(())
}

/// The declarations of the statements of a block.
fn the_declarations_of_a_body_of(
    body: &[Node],
    declarations: &mut Declarations,
    state: &mut DeclCheckState,
    dialect: &dyn crate::dialect::Dialect,
) -> Result<(), SyntaxError> {
    for statement in body {
        the_declarations_of_a_statement(statement, declarations, state, dialect)?;
    }
    Ok(())
}

/// The precedence of the operators.
///
/// The number says how tight an operator binds: a bigger number binds
/// tighter. The table is the one in the v2 documentation, from the
/// loosest to the tightest, and the parser compares the numbers instead
/// of walking a tree of rules. The gaps are there so that a group of
/// operators can be split later without renumbering the rest.
///
/// The table is public because it is the shape of the language: a client
/// that wants to know how two operators bind can ask, and the answer is
/// the same number the parser uses.
pub mod precedence {
    /// The comma, which separates the parts of a statement.
    pub const COMMA: u8 = 1;
    /// The assignments.
    pub const ASSIGN: u8 = 2;
    /// The ternary, `a ? b : c`.
    pub const TERNARY: u8 = 3;
    /// The or-maybe, `a ?? b`.
    pub const COALESCE: u8 = 4;
    /// `or`, `||`.
    pub const OR: u8 = 5;
    /// `and`, `&&`.
    pub const AND: u8 = 6;
    /// The word `not`.
    pub const NOT: u8 = 7;
    pub const MEMBERSHIP: u8 = 8;
    /// `=`, `==`, `!=`, `!==`.
    pub const EQUAL: u8 = 9;
    /// `<`, `>`, `<=`, `>=`.
    pub const COMPARE: u8 = 10;
    pub const REGEX: u8 = 11;
    /// The concatenation, `.`.
    pub const CONCAT: u8 = 12;
    /// The bitwise or, `|`.
    pub const BIT_OR: u8 = 13;
    /// The bitwise exclusive or, `^`.
    pub const BIT_XOR: u8 = 14;
    /// The bitwise and, `&`.
    pub const BIT_AND: u8 = 15;
    /// `<<`, `>>`, `>>>`.
    pub const SHIFT: u8 = 16;
    /// `+`, `-`.
    pub const ADDITIVE: u8 = 17;
    /// `*`, `/`, `//`.
    pub const MULTIPLICATIVE: u8 = 18;
    pub const POWER: u8 = 20;
    /// The operators with one side: `-`, `+`, `!`, `~`, `&`.
    pub const UNARY: u8 = 19;
    /// `++`, `--`.
    pub const INCREMENT: u8 = 21;
}

/// Parse a script into statements.
///
/// The script is a script of the v2, the dialect of the tree.
pub fn parse(source: &str) -> Result<Vec<Node>, SyntaxError> {
    let (tokens, merged_lines) = crate::lexer::tokenize_with_lines(source, crate::dialect::v2())?;
    Parser::new(source, tokens)
        .with_merged_lines(merged_lines)
        .parse_script()
}

/// Parse a script into statements, in the dialect of this name.
///
/// The v2 is the dialect of the tree, and it is the one of every script
/// that does not ask for another one. The v1 has a grammar of its own.
pub fn parse_with(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<Vec<Node>, SyntaxError> {
    if dialect.id().is_au3() {
        return crate::au3::parse(source);
    }
    let (tokens, merged_lines) = crate::lexer::tokenize_with_lines(source, dialect)?;
    Parser::with_dialect(source, tokens, dialect)
        .with_merged_lines(merged_lines)
        .parse_script()
}

/// The names the script calls but does not define, for the runner that
/// includes the libraries of the functions: the v1 searches the `Lib`
/// folder for the `FuncName.ahk` of a call that has no function.
///
/// The parse errors are tolerated: the names are read even when the
/// script does not parse whole.
pub fn the_undefined_functions(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Vec<String> {
    let Ok((tokens, merged_lines)) = crate::lexer::tokenize_with_lines(source, dialect) else {
        return Vec::new();
    };
    let (names, _tokens) =
        the_undefined_functions_of_the_tokens_with_lines(source, tokens, merged_lines, dialect);
    names
}

/// The names the script calls but does not define, and the tokens of the
/// source.
///
/// The tokens are the ones of the source, and they are given back: the
/// runner reads the source once, it reads the names with the tokens it
/// has, and the parse of the whole script reads the same tokens instead of
/// reading the source again.
///
/// The parse errors are tolerated: the names are read even when the
/// script does not parse whole.
pub fn the_undefined_functions_of_the_tokens(
    source: &str,
    tokens: Vec<Token>,
    dialect: &'static dyn crate::dialect::Dialect,
) -> (Vec<String>, Vec<Token>) {
    the_undefined_functions_of_the_tokens_with_lines(source, tokens, Vec::new(), dialect)
}

/// State of a v1 library-discovery parse that can be finished without
/// re-parsing if no new libraries were included.
pub struct PreparedV1Parse {
    parser: Parser,
    statements: Result<Vec<Node>, SyntaxError>,
}

impl PreparedV1Parse {
    /// Complete the remaining script checks on the already-parsed statements.
    pub fn finish(mut self) -> Result<Vec<Node>, SyntaxError> {
        self.parser.collect_missing = false;
        let statements = self.statements?;
        self.parser.the_calls_of_the_v1_are_checked()?;
        self.parser.finish_script_checks(statements)
    }
}

/// Parse a tokenized v1 script once for undefined library calls and return a
/// [`PreparedV1Parse`] to complete loading if no more libraries are added.
pub fn prepare_v1_with_lines(
    source: &str,
    tokens: Vec<Token>,
    merged_lines: crate::lexer::MergedLines,
    dialect: &'static dyn crate::dialect::Dialect,
) -> (Vec<String>, PreparedV1Parse) {
    let mut parser = Parser::with_dialect(source, tokens, dialect).with_merged_lines(merged_lines);
    parser.collect_missing = true;
    let statements = parser.parse_script_body();
    if statements.is_err() {
        let _ = parser.the_calls_of_the_v1_are_checked();
    }
    let missing = core::mem::take(&mut parser.missing_calls);
    (missing, PreparedV1Parse { parser, statements })
}

/// Like [`the_undefined_functions_of_the_tokens`], preserving the continuation
/// `merged_lines` map from [`crate::lexer::tokenize_with_lines`] so v1
/// continuation lines parse identically to the full load.
pub fn the_undefined_functions_of_the_tokens_with_lines(
    source: &str,
    tokens: Vec<Token>,
    merged_lines: crate::lexer::MergedLines,
    dialect: &'static dyn crate::dialect::Dialect,
) -> (Vec<String>, Vec<Token>) {
    let mut parser = Parser::with_dialect(source, tokens, dialect).with_merged_lines(merged_lines);
    parser.collect_missing = true;
    if parser.parse_script().is_err() {
        let _ = parser.the_calls_of_the_v1_are_checked();
    }
    // The parse does not change the tokens: it reads them.
    (parser.missing_calls, parser.tokens)
}

/// Parse a single expression, in the dialect of this name.
///
/// The condition of a `#HotIf` or of a `#If` is an expression: this reads
/// one, and the whole text has to be that one expression -- nothing may
/// come after it.
pub fn parse_the_expression(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<Node, SyntaxError> {
    let tokens = crate::lexer::tokenize_with(source, dialect)?;
    let mut parser = Parser::with_dialect(source, tokens, dialect);
    let expression = parser.parse_expression()?;
    // What comes after the expression may only be the end of the text:
    // anything else is a second expression, and the condition is not one.
    if let Some(token) = parser.tokens[parser.position..]
        .iter()
        .find(|token| token.kind != TokenKind::Eof)
    {
        return Err(SyntaxError {
            message: "the condition is not one expression.".to_string(),
            line: token.line,
            column: token.column,
        });
    }
    Ok(expression)
}

/// The members of a class: the methods, the properties, the properties
/// that have a getter or a setter, and the classes that it holds.
/// The text of a type specifier, the name its count writes when it is one
/// name, the expression its count writes when it is more, and the call
/// expression when the type specifier itself is a call (such as `CString(32, "UTF-8")`).
type TheTypeSpecifier = (String, Option<String>, Option<Box<Node>>, Option<Box<Node>>);

struct TheMembersOfAClass {
    methods: Vec<MethodDef>,
    properties: Vec<PropertyDef>,
    accessors: Vec<AccessDef>,
    nested: Vec<Node>,
    fields: Vec<FieldDef>,
    pack: u8,
}

/// The place of a parameter of a command of the v1.
///
/// The text of the parameter is the text of the script, and the tokens of it
/// are the tokens that it is made of: the expression of the parameter is
/// read from them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the piece
/// of a text that the v1 cuts in the middle is not a range of tokens, and it
/// has none.
#[derive(Clone, Debug)]
struct ThePlaceOfTheParameter {
    /// The text of the parameter, the way the script wrote it.
    text: String,
    /// The first character of the parameter: the line and the column.
    from: (u32, u32),
    /// The end of the parameter: the line and the column, the end being
    /// outside of it.
    to: (u32, u32),
    /// The tokens of the parameter: the first one and the one that comes
    /// after it.
    tokens: Option<(usize, usize)>,
}

/// A call of the script whose arity is checked at the end of the parse.
///
/// Measured on the binary of v1.1.37.02: the v1 refuses the
/// call of a function at the load, and the name of a function of the script
/// may be defined after the call: the arity of it is known only when the
/// parse is over.
struct TheCallOfTheScript {
    /// The name of the function, in lower case.
    name: String,
    /// The name as the script wrote it.
    ///
    /// The name in lower case is the one the arity is checked with, and this
    /// one is the one the runner looks a library for: the `Lib\FuncName.ahk`
    /// of the v1 is a file, and a file system that tells the case apart
    /// (`ext4`, `btrfs`, `APFS`) finds `TheAnswer.ahk` and not
    /// `theanswer.ahk`.
    written: String,
    /// The number of the arguments of the call.
    count: usize,
    /// The groups of the arguments that are not there: the place of the first
    /// one of the group and the number of them.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// counts the arguments that are not there, and the place where they are
    /// decides the complaint of the call: the `f(, 1)` is refused with "Blank
    /// parameter" and the `f(1,)` is refused with "Too many parameters passed
    /// to function." when f takes one parameter.
    blanks: Vec<(usize, usize)>,
    /// Whether the number of the arguments is checked here.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// number of the arguments of a method is not checked at the load -- the
    /// `o.Say(1, 2)` is accepted -- and the list of the arguments that ends
    /// with a blank is refused at the load all the same: the `o.Say(1,)` is
    /// refused with "Blank parameter".
    the_arity_is_checked: bool,
    /// The scope of the call: the chain of the names of the functions that
    /// hold it.
    ///
    /// Measured on the binary of the v2.0.33: the scope says which function
    /// of the script the call may see: a function that is written inside
    /// another one is a name of the scope of the function that has it.
    scope: Vec<String>,
    /// Module namespace where the call appeared (`"__main"` at root).
    module: String,
    /// The text of the call, the way the script wrote it (for v2 calls, or precomputed).
    source: String,
    /// Deferred `(at, the_call_is_the_statement)` for v1 calls so error source text is
    /// only reconstructed on failure paths rather than eagerly per call.
    v1_location: Option<(usize, bool)>,
    /// The place of the call in the script.
    line: u32,
    column: u32,
    /// The failure of the call when the parenthesis that closes the list of
    /// the arguments is not there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// does not need that parenthesis when the name of the call is not a
    /// function, and the failure waits for the end of the parse: the name
    /// may be a function of the script that is defined later.
    missing: Option<SyntaxError>,
}

/// The label that a command of the script names.
///
/// Measured on the binary of v1.1.37.02: the label that a
/// command names is checked when the script loads, and the names of the
/// labels of the script are known only at the end of the parse.
struct TheLabelOfTheScript {
    /// The text of the parameter that names the label.
    text: String,
    /// Whether the name of a function of the script is accepted there.
    ///
    /// The action of a hotkey and the body of a timer may be a function, and
    /// the `GroupAdd` names a label and nothing else.
    function: bool,
    /// The line of the command that names the label.
    line: u32,
}

/// A hotkey of the v1, and the place it was written.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the hotkey
/// that is declared twice is refused when the script loads, and the names of
/// the hotkeys are known only at the end of the parse.
struct TheHotkeyOfTheScript {
    /// The name of the hotkey.
    name: crate::v1::TheName,
    /// The `#If` / `#IfWin*` condition active at the hotkey's definition.
    condition: String,
    /// The line of the definition.
    line: u32,
}

/// A hotkey of the v2, and the condition it was written under.
///
/// Measured on the binary of the v2.0.33: the hotkey of the v2 is the name
/// of it and the condition of the `#HotIf` that comes before it, and the
/// condition is the text of it: the same name under two different conditions
/// is two hotkeys, and the same name under the same condition is one hotkey
/// written twice, which is refused with "Duplicate hotkey.".
struct TheHotkeyOfTheV2 {
    /// The name of the hotkey, as the script spelled it.
    name: String,
    /// The text of the condition of the `#HotIf`, and the empty text when
    /// the hotkey was written without one.
    condition: String,
}

/// The recursive descent parser.
pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
    /// The names the script defines: its functions and its classes.
    defined: BTreeSet<String>,
    /// The number of anonymous definitions of functions the script wrote.
    ///
    /// An anonymous definition has no name of the script, so the tree gives
    /// it one of its own: the definition of the run is found by it when a
    /// parenthesis calls the function at once.
    anonymous_definitions: usize,
    /// Whether the parser is currently reading the header expression of a
    /// block-taking construct (`if`, `while`, `switch`, `for`, `loop`), where
    /// a trailing `{` opens the construct's body rather than an anonymous
    /// function definition expression.
    in_block_header: bool,
    /// The classes of the script, and the name they were written with.
    ///
    /// The name of a class is a name of the script: it may not be the
    /// output variable of an assignment.
    classes: BTreeMap<String, String>,
    /// The functions of the top level of the script, mapped from lower case
    /// to the spelling written in the declaration.
    ///
    /// A name may be declared only once, and a function that is written
    /// inside another one is not a name of the script.
    functions: BTreeMap<String, String>,
    /// The nested functions declared directly inside each active function,
    /// method, accessor, or hotkey scope, in lockstep with `self.assignments`.
    nested_functions: Vec<BTreeMap<String, String>>,
    /// The explicit `catch <Class>` references collected in each active scope,
    /// in lockstep with `self.assignments` and `self.nested_functions`.
    catch_classes: Vec<Vec<CatchClassRef>>,
    /// The arity of the functions of the script: the name, the least number
    /// of the arguments and the most.
    ///
    /// The v1 refuses the call of a function at the load, and the number of
    /// the arguments of it is one of the things that it refuses there.
    arities: BTreeMap<String, (usize, usize)>,
    /// The arity of the functions that are written inside another one, and the
    /// scope of each of them.
    ///
    /// Measured on the binary of the v2.0.33: a function that is written
    /// inside another one is a name of the scope of the function that has it,
    /// and it hides the function of the machine of the same name there: the
    /// `Log(m, l := "INFO") { }` of a function and the `Log("a", "INFO")` of
    /// another one that is inside it are one call with two parameters.
    arities_of_the_nested: Vec<(String, Vec<String>, (usize, usize))>,
    /// Lowercased local variable and parameter names known in each function,
    /// method, accessor, or hotkey scope, used so local bindings shadow
    /// top-level functions and built-ins when checking v2 call arities.
    scope_locals: BTreeMap<Vec<String>, BTreeSet<String>>,
    /// The names of the functions that are around the one that is being read.
    ///
    /// The scope of a call is the chain of the names of the functions that
    /// hold it, and it says which function of the script the call may see.
    scope_of_the_functions: Vec<String>,
    /// The names of the functions of the script, known before the lines of it
    /// are read.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// knows the name of a function that the script defines further down when
    /// it decides what the rest of the line is: the `f(1) { return 2 }` is
    /// refused with "Unexpected "{" when f is a function of the script, and
    /// the `MyFunc() { return 2 }` is refused with "Call to nonexistent
    /// function." when it is not.
    functions_of_the_script: BTreeSet<String>,
    /// The calls of the script that the v1 refuses at the load.
    ///
    /// The name of a function of the script may be defined after the call, so
    /// the calls wait for the end of the parse.
    calls: Vec<TheCallOfTheScript>,
    /// The names the script calls but does not define: the runner reads
    /// them to include the libraries of the functions, the way the v1
    /// searches the `Lib` folder for the `FuncName.ahk` of a call.
    collect_missing: bool,
    missing_calls: Vec<String>,
    /// The names of the functions that a `#DllImport` of the AHK_H made.
    ///
    /// The fork reads one of them the way a command is written; the v1
    /// alone reads no function of the script that way.
    /// Names explicitly imported via v2.1 `#Import ... {Name, Orig as Alias}`.
    imported_names: BTreeSet<String>,
    /// Current module namespace in lower case (`"__main"` at file root, updated by `#Module`).
    current_module: String,
    /// Active top-level `#StructPack` alignment (0 = natural alignment, or 1/2/4/8).
    struct_pack: u8,
    /// Top-level declarations scoped by `(module, is_class, name_lower)` for duplicate checking.
    module_declarations: BTreeSet<(String, bool, String)>,
    /// Arities of top-level functions in non-root `#Module` blocks: `(module, name_lower) -> (min, max)`.
    module_arities: BTreeMap<(String, String), (usize, usize)>,
    imports_of_the_dll: BTreeSet<String>,
    /// The built-ins of the dialect, indexed by the name in lower case.
    ///
    /// The parser asks the table for a name once for every call of the
    /// script, and the table of the v1 has 288 rows: the index is the walk
    /// of the tree of the names, and it does not lower a name into a new
    /// string for every call.
    index: crate::builtins::TheIndexOfTheBuiltins,
    /// The `until` of the v1 that no loop takes.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `until` of the v1 is the condition of the loop whose body is the
    /// statement before it, and the one that no loop takes is refused when
    /// the load is over: the error of a line that comes later is the one
    /// that is reported.
    untils_without_a_loop: Vec<(String, u32, u32)>,
    /// The place of the first `else` of the v1 that no `if` takes.
    ///
    /// Measured on the binary of v1.1.37.02: the `else` that has no `if`
    /// before it is refused when the load is over -- the refusal of a call
    /// that is no function comes before it, and the refusal of the label
    /// that a command names comes after it -- and the first one of them is
    /// the one that is named.
    the_else_without_an_if: Option<(u32, u32)>,
    /// The refusal of the brace that closes nothing, when the dialect waits
    /// for the rest of the load before it reports it.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 does not refuse the line
    /// at once. It reads the rest of the line as a statement and defers the
    /// `Unexpected "}"` behind every other refusal of the load, so the order
    /// is the refusal of the rest of the line, then the refusal of the lines
    /// that come after it, and only then the brace. The first brace of the
    /// script is the one that is named.
    the_stray_brace: Option<SyntaxError>,
    /// The refusal of the dot that joins two values and that has no operand
    /// after it, when the dialect waits for the rest of the load before it
    /// reports it.
    ///
    /// Measured on the binary of v1.1.37.02: the `x := "a" .` is refused with
    /// "Ambiguous or invalid use of "."." and the dot, and the complaint of a
    /// line that holds no action comes before it -- the `x := "a" .` that the
    /// `1` of the next line follows is refused with the line of the `1`.
    the_dot_without_an_operand: Option<SyntaxError>,
    /// The line and the column where the statement that follows a brace that
    /// closes nothing begins: the text that a refusal of that statement names
    /// is the rest of the line, and not the whole line.
    the_rest_of_the_line: Option<(u32, u32)>,
    /// The labels that the commands of the script name.
    ///
    /// Measured on the binary of v1.1.37.02: the label that a
    /// command names is checked when the script loads, and the names of the
    /// labels of the script are known only at the end of the parse.
    labels: Vec<TheLabelOfTheScript>,
    /// The names of the labels of the script, in lower case.
    ///
    /// The label that a command names may be written anywhere in the script,
    /// and the name of a label does not know its case.
    label_names: BTreeSet<String>,
    /// The hotkeys of the v1, and the place they were written.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// hotkey that is declared twice is refused when the script loads, and
    /// the names of the hotkeys are known only at the end of the parse.
    hotkeys: Vec<TheHotkeyOfTheScript>,
    /// The names of the hotkeys of the v2, for the refusal of a duplicate.
    ///
    /// The hotkey of the v2 is not the label of the v1, and the name of it is
    /// kept as the script spelled it: the duplicate is refused without its
    /// case. The condition of the `#HotIf` that comes before it is a part of
    /// the hotkey too.
    hotkeys_of_the_v2: Vec<TheHotkeyOfTheV2>,
    /// Whether the parser is reading the action of a hotkey of the v1.
    ///
    /// The action of a hotkey is a statement of the script, and the line of
    /// it is not the line of another hotkey.
    in_the_action_of_a_hotkey: bool,
    /// Whether the parser is reading the body of a hotkey of the v2.
    ///
    /// The body of a hotkey is the body of a function, and the `local` and
    /// the `static` are declarations in it.
    in_the_body_of_a_hotkey: bool,
    /// The condition of the `#HotIf` that came before, and the text of it.
    ///
    /// The hotkey of the v2 is the name of it and this condition, and the
    /// same name under two different conditions is two hotkeys.
    the_condition_of_the_hot_if: String,
    /// Whether the parser is reading the condition of an `if`.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `if` and the `while` may come inside the line of the condition of an
    /// `if`, and nowhere else.
    in_the_condition_of_an_if: bool,
    /// The assignments of the script, one list for each function.
    ///
    /// The list of the top level is the first one, and the list of a
    /// function is the one that is pushed when its body is read.
    assignments: Vec<Vec<Assignment>>,
    /// The parameters of the functions that are being parsed.
    ///
    /// A declaration may not name a parameter: v2 says so.
    parameters: Vec<Vec<String>>,
    /// Whether the parser is inside a class.
    ///
    /// The `super` of v2 is only valid inside a class.
    in_class: bool,
    /// Whether the parser is inside a function.
    ///
    /// A function may not contain a class: v2 refuses it at the load.
    in_function: bool,
    /// The operator that may not follow a literal text.
    ///
    /// Measured on the binary of v2.0.19: the error is named
    /// when the expression that holds the operator is done, and the text it
    /// names is the operator and the rest of that expression.
    pending_literal: Option<PendingLiteral>,
    /// The expressions that may hold that operator.
    ///
    /// The expression that holds it is the one of the statement, and that
    /// one is the one that names the error.
    expressions: Vec<usize>,
    /// The place where the statement that is being read begins.
    ///
    /// Measured on the binary of v2.0.19: a token that
    /// cannot be there names the statement it is in, and the text is the
    /// statement and the token.
    statement_start: usize,
    /// The base of every class of the script, and the place it was written.
    ///
    /// Measured on the binary of v2.0.19: the base of a
    /// class is a class of the script or a class that a script can read,
    /// and the one that is not there is refused at the load.
    bases: Vec<(String, String, u32, u32)>,
    /// The names of the classes of the script that are structs.
    ///
    /// Measured on the binary of v2.1-alpha.39: a struct is not a base
    /// class, so a `class` that extends one is refused at the load.
    structs: Vec<String>,
    /// The names that the script is building, and the ones that are open.
    ///
    /// Measured on the binary of v2.0.19: the percent sign
    /// that closes a name that the script builds is the end of it, and not
    /// the beginning of another one: `%x%` is one name.
    derefs: usize,
    /// The bracket that closes the value that is being read.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// operand that is not there and the bracket that closes the value is the
    /// empty text: the `x := (1 +)` is accepted, and the `x := )` is refused
    /// with "Unexpected ")"". The bracket of the block is not one of them: the
    /// `f() { x := 1 +}` is refused with "Unexpected "}"".
    expected_bracket: Option<&'static str>,
    /// The blocks that the parser is inside.
    ///
    /// Measured on the binary of v2.0.19: the construct whose body is on the
    /// line of the brace that opens it names the construct at the top of
    /// the script, and the brace that closes it when it is inside a block.
    blocks: usize,
    /// The comma that ends the value that is being read.    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// comma that separates the items of a list ends the value that is being
    /// read: the `SubStr("abc", 1 +, 1)` is the operand that is not there.
    the_comma_ends_the_value: bool,
    /// Whether the list of the v1 is being read.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the expression of a
    /// statement ends at the comma, and the rest of the line is the list
    /// of v1. The assignment of an item of that list is not the output
    /// variable of the statement: the name of a built-in is refused with
    /// "This Func cannot be assigned a value." and not with "This Func
    /// cannot be used as an output variable.".
    in_the_legacy_list: bool,
    /// Whether the items of the list of the v1 are being read.
    ///
    /// The line of the v1 that holds an operand that is not there collapses
    /// into the first target of the line, and the items of the list of the
    /// line are the only statements whose expression keeps the shape that
    /// the collapse carries. A statement of its own line keeps the value
    /// that the operand that is not there poisons.
    in_the_items_of_the_list_of_the_v1: bool,
    /// Whether the value that was read last came from a parenthesis.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: the mark that
    /// follows a parenthesis is the chain on a value -- `(holder?.Prop)?.Inner`
    /// is an `UnsetError` -- and the one that follows a name or an access is the
    /// name that may be absent: `holder.Prop?.Inner` has no value.
    the_value_came_from_a_group: bool,
    /// The place of the bracket or of the brace that opened the index or
    /// the literal that was read last.
    ///
    /// The v1 names it when it refuses the method call whose name is not a
    /// key alone (`x[y, z](prms)`, `[y, z](prms)` and `{…}(prms)`).
    the_open_of_a_bracket: usize,
    /// The loops that the parser is inside.
    ///
    /// Measured on the binary of v2.0.19: the `break` and the
    /// `continue` need a loop around them, and the script is refused at the
    /// load when there is none. Measured: the number of the
    /// loops is also the level that a `break N` or a `continue N` may name,
    /// and a level above it is refused at the load.
    loops: usize,
    /// The labels that are written before a loop, with the depth of the
    /// loops where each of them is written: `break label` counts the loops
    /// between its own and the one that the label names.
    label_loops: Vec<(String, usize, bool)>,
    /// Whether the `*` that follows an argument spreads the value of it.
    ///
    /// Measured on the binary of v2.0.19: the last argument
    /// of a call may carry a star -- `f(arr*)` calls `f` with every item of
    /// `arr` -- and the star of a multiplication is not one. The parser
    /// knows the two apart by what follows the star: only a star with a
    /// comma or a closing parenthesis after it is a spread.
    the_star_spreads_the_argument: bool,
    /// The refusal of the mark of an operand of an operator, waiting for the
    /// statement that holds it to be read.
    ///
    /// Measured on the binary of v2.0.33: the refusal of such a mark comes
    /// after the refusals of the parse -- the `:` that a ternary misses, the
    /// words of `IsSet`, the brace that closes a function -- and before the
    /// refusal of the arity of a call, so the statement that holds the mark is
    /// read to its end before the mark is refused.
    the_refusal_of_the_mark_of_an_operand: Option<SyntaxError>,
    /// Current nesting depth of recursive block/expression descent.
    recursion_depth: usize,
    /// The dialect that the parser speaks.
    ///
    /// The v2 is the dialect of the tree, and it is the one of every script
    /// that does not ask for another one. The v1 has a grammar of its own:
    /// the legacy command, the equal sign that assigns, and the body of a
    /// single statement.
    dialect: &'static dyn crate::dialect::Dialect,
    /// The lines of the source, the way the script wrote them.
    ///
    /// The text of the legacy dialect is the text of the script, and the
    /// tokens know whether a space came before them and not how many spaces
    /// there were: the lines are what keep the spaces of the script.
    lines: Vec<String>,
    /// The delimiter of the commands of the v1, and the line where each one
    /// begins.
    ///
    /// Measured on the binary of v1.1.37.02: the `#Delimiter` of the v1
    /// changes the character that separates the parameters of a command, and
    /// it holds from the line of the directive onwards: the `#Delimiter -`
    /// and the `Sleep- 1` that comes after it are the `Sleep` of one
    /// millisecond, and the `MsgBox, Test` that comes after it is a line
    /// that holds no action.
    delimiters: Vec<(u32, String)>,
    /// The escape character of every line of the script.
    ///
    /// Measured on the binary of v1.1.37.02: the `#EscapeChar` of the v1
    /// changes the character that escapes, and it holds from the line of the
    /// directive onwards. The list is empty when the script has no directive
    /// of the name, and the backtick is the escape of every line then.
    the_escape_chars: Vec<char>,
    /// The comment flag of every line of the script.
    ///
    /// Measured on the binary of v1.1.37.02: the `#CommentFlag` of the v1
    /// changes the character that begins a comment, and it holds from the line
    /// of the directive onwards. The list is empty when the script has no
    /// directive of the name, and the semicolon is the flag of every line then.
    the_comment_flags: Vec<String>,
}

/// An assignment of the script, and the place it was written.
struct Assignment {
    /// The name of the variable that is written.
    name: String,
    /// The operator of the assignment.
    op: AssignOp,
    /// The line of the assignment.
    line: u32,
    /// The column of the name.
    column: u32,
    /// Whether the assignment is the output variable of the statement.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the `:=` of a
    /// statement is the output variable of it, and the same `:=` inside a
    /// list or inside the arguments of a call is an expression. The
    /// refusal of the name of a built-in says which one it is: "This
    /// Func cannot be used as an output variable." and "This Func cannot
    /// be assigned a value.".
    the_output_variable: bool,
}

/// An explicit class name written in a v2 `catch <Class>` clause.
struct CatchClassRef {
    /// The class name written after `catch`.
    name: String,
    /// The `Specifically:` text (`Class` or `Class as var`).
    specifically: String,
    /// The line of the class name.
    line: u32,
    /// The column of the class name.
    column: u32,
}

/// The state of the parser, as it is between the statements.
///
/// Measured on the binary of the v2.0.33: the refusal of an expression
/// does not stop the load of the script, and the parser goes on with the
/// state that it had before the statement that failed -- the depth of the
/// blocks, the scope of the functions and the hotkeys are the things that
/// the refusal of the load is decided by.
///
/// The lists are kept by their length: the part of them that is there is
/// the one that the statements before have written, and the one that the
/// statement that failed has added is of no account.
struct TheStateBetweenTheStatements {
    /// The depth of the blocks that the parser is inside.
    blocks: usize,
    /// The number of the names that the script builds that are open.
    derefs: usize,
    /// The number of the loops that the parser is inside.
    loops: usize,
    /// The place where the statement that is being read begins.
    statement_start: usize,
    /// Whether the parser is reading the action of a hotkey of the v1.
    in_the_action_of_a_hotkey: bool,
    /// Whether the parser is reading the body of a hotkey of the v2.
    in_the_body_of_a_hotkey: bool,
    /// Whether the parser is reading the condition of an `if`.
    in_the_condition_of_an_if: bool,
    /// Whether the parser is inside a class.
    in_class: bool,
    /// Whether the parser is inside a function.
    in_function: bool,
    /// Whether the comma ends the value that is being read.
    the_comma_ends_the_value: bool,
    /// Whether the list of the v1 is being read.
    in_the_legacy_list: bool,
    /// Whether the items of the list of the v1 are being read.
    in_the_items_of_the_list_of_the_v1: bool,
    /// Whether the value that was read last came from a parenthesis.
    the_value_came_from_a_group: bool,
    /// Whether the `*` that follows an argument spreads the value of it.
    the_star_spreads_the_argument: bool,
    /// The refusal of the mark of an operand of an operator that is waiting.
    the_refusal_of_the_mark_of_an_operand: Option<SyntaxError>,
    /// The operator that may not follow a literal text.
    pending_literal: Option<PendingLiteral>,
    /// The bracket that closes the value that is being read.
    expected_bracket: Option<&'static str>,
    /// The number of the functions whose parameters are being read.
    parameters: usize,
    /// The number of the functions that are around the one being read.
    scope_of_the_functions: usize,
    /// The number of the scopes of the assignments.
    assignments: usize,
    /// The number of the scopes of the nested functions.
    nested_functions: usize,
    /// The number of the scopes of the catch classes.
    catch_classes: usize,
    /// The number of the expressions that are being read.
    expressions: usize,
    /// The number of the labels that are written before a loop.
    label_loops: usize,
    /// The number of the calls that are recorded.
    calls: usize,
    /// The number of the labels that the commands of the script name.
    labels: usize,
    /// The number of the hotkeys of the v1.
    hotkeys: usize,
    /// The number of the hotkeys of the v2.
    hotkeys_of_the_v2: usize,
    /// The number of the `until` of the v1 that no loop takes.
    untils_without_a_loop: usize,
    /// The number of the classes whose base is named.
    bases: usize,
    /// The number of the structs of the script.
    structs: usize,
    /// The number of the names that the script calls but does not define.
    missing_calls: usize,
    /// The number of the functions that are written inside another one.
    arities_of_the_nested: usize,
}

/// The operator that may not follow a literal text.
///
/// Measured on the binary of v2.0.19: the error that names
/// it is named when the expression that holds it is done, and the text that
/// it names is the operator and the rest of that expression. The line it
/// names is the line of that expression.
#[derive(Clone, Copy)]
struct PendingLiteral {
    /// The place of the operator in the tokens of the parser.
    at: usize,
    /// The line of the expression that holds the operator.
    line: u32,
    /// The column of the expression that holds the operator.
    column: u32,
}

/// The state of the parser, kept while a text that may not be an expression
/// is read.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the tail of
/// the `if` of the v1 is a text that the v1 reads as the parameters of a
/// command when it is not an expression, and the read of it may fail. The
/// state is kept so that the failure does not leave the parser in a strange
/// place.
struct TheStateOfTheParser {
    /// The place of the token that is being read.
    position: usize,
    /// The place of the statement that is being read.
    statement_start: usize,
    /// The number of the expressions that may hold the operator that may not
    /// follow a literal text.
    expressions: usize,
    /// The operator that may not follow a literal text: the place of it, the
    /// line of it and the column of it.
    pending_literal: Option<(usize, u32, u32)>,
    /// The number of the names that the script is building and that are open.
    derefs: usize,
    /// The number of the assignments of the scope that is being read.
    assignments: usize,
    /// The number of the calls of the script.
    calls: usize,
}

/// The delimiter of the commands of the v1, and the line where each one
/// begins.
///
/// Measured on the binary of v1.1.37.02: the `#Delimiter` of the v1 changes
/// the character that separates the parameters of a command, and it holds
/// from the line of the directive onwards: the `#Delimiter -` and the
/// `Sleep- 1` that comes after it are the `Sleep` of one millisecond, and
/// the `MsgBox, Test` that comes after it is a line that holds no action.
fn the_delimiters_of_the_source(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Vec<(u32, String)> {
    if !dialect.is_the_v1() || !crate::lexer::the_source_has_the_directive(source, "#delimiter") {
        return Vec::new();
    }
    let mut delimiters = Vec::new();
    let mut in_block_comment = false;
    for (number, line) in source.lines().enumerate() {
        let Some(trimmed) = crate::lexer::advance_v1_comment_line(line, &mut in_block_comment)
        else {
            continue;
        };
        if !trimmed.starts_with('#') {
            continue;
        }
        let lower = trimmed.to_lowercase();
        let Some(rest) = lower.strip_prefix("#delimiter") else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            continue;
        }
        let argument = trimmed["#delimiter".len()..].trim();
        let Some(first) = argument.chars().next() else {
            continue;
        };
        delimiters.push((number as u32 + 1, first.to_string()));
    }
    delimiters
}

type NestedArityMatch<'a> = ((&'a usize, &'a usize), usize);
type NestedArityMap<'a> = BTreeMap<&'a str, Vec<(&'a [String], &'a (usize, usize))>>;

impl Parser {
    /// A parser over the tokens, in the dialect of the tree.
    ///
    /// The source is the text that the tokens came from: the text of the
    /// legacy dialect is the text of the script, and the tokens know whether
    /// a space came before them and not how many spaces there were.
    pub fn new(source: &str, tokens: Vec<Token>) -> Self {
        Self::with_dialect(source, tokens, crate::dialect::v2())
    }

    /// A parser over the tokens, in the dialect of this name.
    ///
    /// The source is the text that the tokens came from: the text of the
    /// legacy dialect is the text of the script, and the tokens know whether
    /// a space came before them and not how many spaces there were.
    pub fn with_dialect(
        source: &str,
        tokens: Vec<Token>,
        dialect: &'static dyn crate::dialect::Dialect,
    ) -> Self {
        // Measured on the binary of v2.0.19: the script may
        // begin with the byte order mark, and the mark is not a character of
        // it. The lexer takes the mark away, and the lines of the source are
        // the ones that the lexer counted.
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        Self {
            tokens,
            position: 0,
            defined: BTreeSet::new(),
            anonymous_definitions: 0,
            in_block_header: false,
            classes: BTreeMap::new(),
            functions: BTreeMap::new(),
            nested_functions: vec![BTreeMap::new()],
            catch_classes: vec![Vec::new()],
            arities: BTreeMap::new(),
            arities_of_the_nested: Vec::new(),
            scope_locals: BTreeMap::new(),
            scope_of_the_functions: Vec::new(),
            functions_of_the_script: BTreeSet::new(),
            calls: Vec::new(),
            collect_missing: false,
            missing_calls: Vec::new(),
            imported_names: BTreeSet::new(),
            current_module: "__main".to_string(),
            struct_pack: 0,
            module_declarations: BTreeSet::new(),
            module_arities: BTreeMap::new(),
            imports_of_the_dll: BTreeSet::new(),
            index: crate::builtins::TheIndexOfTheBuiltins::new(dialect.builtins()),
            untils_without_a_loop: Vec::new(),
            the_else_without_an_if: None,
            the_stray_brace: None,
            the_dot_without_an_operand: None,
            the_rest_of_the_line: None,
            labels: Vec::new(),
            label_names: BTreeSet::new(),
            label_loops: Vec::new(),
            hotkeys: Vec::new(),
            hotkeys_of_the_v2: Vec::new(),
            in_the_action_of_a_hotkey: false,
            in_the_body_of_a_hotkey: false,
            the_condition_of_the_hot_if: String::new(),
            in_the_condition_of_an_if: false,
            assignments: vec![Vec::new()],
            parameters: Vec::new(),
            in_class: false,
            in_function: false,
            pending_literal: None,
            expressions: Vec::new(),
            statement_start: 0,
            bases: Vec::new(),
            structs: Vec::new(),
            derefs: 0,
            expected_bracket: None,
            blocks: 0,
            the_comma_ends_the_value: false,
            in_the_legacy_list: false,
            in_the_items_of_the_list_of_the_v1: false,
            the_value_came_from_a_group: false,
            the_open_of_a_bracket: 0,
            loops: 0,
            the_star_spreads_the_argument: false,
            the_refusal_of_the_mark_of_an_operand: None,
            recursion_depth: 0,
            lines: source.split('\n').map(|line| line.to_string()).collect(),
            delimiters: the_delimiters_of_the_source(source, dialect),
            the_escape_chars: crate::lexer::the_escape_chars_of_the_source(source, dialect),
            the_comment_flags: crate::lexer::the_comment_flags_of_the_source(source, dialect),
            dialect,
        }
    }

    /// Replace physical lines that absorbed a continuation section with the
    /// merged text that the lexer produced for them, so verbatim parameter
    /// slices align with the columns of the merged tokens.
    pub fn with_merged_lines(mut self, merged_lines: Vec<(u32, String)>) -> Self {
        for (line_number, merged) in merged_lines {
            if let Some(slot) = self.lines.get_mut(line_number.saturating_sub(1) as usize) {
                *slot = merged;
            }
        }
        self
    }

}

mod declarations;
mod expr;
mod helpers;
mod load_checks;
mod statements;
mod v1_commands;

#[allow(unused_imports)]
pub(super) use expr::*;

#[cfg(test)]
mod tests;
