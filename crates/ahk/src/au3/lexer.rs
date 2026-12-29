//! Isolated AutoIt v3.3.18.0 lexer (`#![no_std]` / `alloc` only).
//!
//! Lexical rules measured against official `AutoIt3_x64.exe` 3.3.18.0:
//! - Variables start with `$` (`$[A-Za-z0-9_]+`), case-insensitive.
//! - Macros start with `@` (`@[A-Za-z0-9_]+`), case-insensitive.
//! - Line comments start with `;` anywhere outside strings (no leading space required).
//! - Block comments `#cs` / `#comments-start` ... `#ce` / `#comments-end` are nestable,
//!   case-insensitive, and allow trailing text on the opening/closing lines.
//! - Line continuation: whitespace + `_` + optional horizontal whitespace/comment + newline.
//! - Strings: `"..."` (escaped by `""`) and `'...'` (escaped by `''`), no backtick escape.
//! - Hex integers `0x...`: `<= 8` hex digits wrap as signed `Int32` (`0xFFFFFFFF == -1`),
//!   `> 8` hex digits parse as signed `Int64`.
//! - Scientific floats (`1e2`, `.5`, `1.5e-3`) produce `Double`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::lexer::SyntaxError;

/// All 44 reserved keywords of AutoIt 3.3.18.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3Keyword {
    And,
    ByRef,
    Case,
    Const,
    ContinueCase,
    ContinueLoop,
    Default,
    Dim,
    Do,
    Else,
    ElseIf,
    EndFunc,
    EndIf,
    EndSelect,
    EndSwitch,
    EndWith,
    Enum,
    Exit,
    ExitLoop,
    False,
    For,
    Func,
    Global,
    If,
    In,
    Local,
    Next,
    Not,
    Null,
    Or,
    ReDim,
    Return,
    Select,
    Static,
    Step,
    Switch,
    Then,
    To,
    True,
    Until,
    Volatile,
    WEnd,
    While,
    With,
}

impl Au3Keyword {
    pub fn from_ident(s: &str) -> Option<Self> {
        // Fast ASCII case-insensitive match on length first.
        match s.len() {
            2 => {
                if s.eq_ignore_ascii_case("do") {
                    Some(Self::Do)
                } else if s.eq_ignore_ascii_case("if") {
                    Some(Self::If)
                } else if s.eq_ignore_ascii_case("in") {
                    Some(Self::In)
                } else if s.eq_ignore_ascii_case("or") {
                    Some(Self::Or)
                } else if s.eq_ignore_ascii_case("to") {
                    Some(Self::To)
                } else {
                    None
                }
            }
            3 => {
                if s.eq_ignore_ascii_case("and") {
                    Some(Self::And)
                } else if s.eq_ignore_ascii_case("dim") {
                    Some(Self::Dim)
                } else if s.eq_ignore_ascii_case("for") {
                    Some(Self::For)
                } else if s.eq_ignore_ascii_case("not") {
                    Some(Self::Not)
                } else {
                    None
                }
            }
            4 => {
                if s.eq_ignore_ascii_case("case") {
                    Some(Self::Case)
                } else if s.eq_ignore_ascii_case("else") {
                    Some(Self::Else)
                } else if s.eq_ignore_ascii_case("enum") {
                    Some(Self::Enum)
                } else if s.eq_ignore_ascii_case("exit") {
                    Some(Self::Exit)
                } else if s.eq_ignore_ascii_case("func") {
                    Some(Self::Func)
                } else if s.eq_ignore_ascii_case("next") {
                    Some(Self::Next)
                } else if s.eq_ignore_ascii_case("null") {
                    Some(Self::Null)
                } else if s.eq_ignore_ascii_case("step") {
                    Some(Self::Step)
                } else if s.eq_ignore_ascii_case("then") {
                    Some(Self::Then)
                } else if s.eq_ignore_ascii_case("true") {
                    Some(Self::True)
                } else if s.eq_ignore_ascii_case("wend") {
                    Some(Self::WEnd)
                } else if s.eq_ignore_ascii_case("with") {
                    Some(Self::With)
                } else {
                    None
                }
            }
            5 => {
                if s.eq_ignore_ascii_case("byref") {
                    Some(Self::ByRef)
                } else if s.eq_ignore_ascii_case("const") {
                    Some(Self::Const)
                } else if s.eq_ignore_ascii_case("endif") {
                    Some(Self::EndIf)
                } else if s.eq_ignore_ascii_case("false") {
                    Some(Self::False)
                } else if s.eq_ignore_ascii_case("local") {
                    Some(Self::Local)
                } else if s.eq_ignore_ascii_case("redim") {
                    Some(Self::ReDim)
                } else if s.eq_ignore_ascii_case("until") {
                    Some(Self::Until)
                } else if s.eq_ignore_ascii_case("while") {
                    Some(Self::While)
                } else {
                    None
                }
            }
            6 => {
                if s.eq_ignore_ascii_case("elseif") {
                    Some(Self::ElseIf)
                } else if s.eq_ignore_ascii_case("global") {
                    Some(Self::Global)
                } else if s.eq_ignore_ascii_case("return") {
                    Some(Self::Return)
                } else if s.eq_ignore_ascii_case("select") {
                    Some(Self::Select)
                } else if s.eq_ignore_ascii_case("static") {
                    Some(Self::Static)
                } else if s.eq_ignore_ascii_case("switch") {
                    Some(Self::Switch)
                } else {
                    None
                }
            }
            7 => {
                if s.eq_ignore_ascii_case("default") {
                    Some(Self::Default)
                } else if s.eq_ignore_ascii_case("endfunc") {
                    Some(Self::EndFunc)
                } else if s.eq_ignore_ascii_case("endwith") {
                    Some(Self::EndWith)
                } else {
                    None
                }
            }
            8 => {
                if s.eq_ignore_ascii_case("exitloop") {
                    Some(Self::ExitLoop)
                } else if s.eq_ignore_ascii_case("volatile") {
                    Some(Self::Volatile)
                } else {
                    None
                }
            }
            9 => {
                if s.eq_ignore_ascii_case("endselect") {
                    Some(Self::EndSelect)
                } else if s.eq_ignore_ascii_case("endswitch") {
                    Some(Self::EndSwitch)
                } else {
                    None
                }
            }
            12 => {
                if s.eq_ignore_ascii_case("continuecase") {
                    Some(Self::ContinueCase)
                } else if s.eq_ignore_ascii_case("continueloop") {
                    Some(Self::ContinueLoop)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

/// Operators and punctuation in AutoIt 3.3.18.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3Op {
    Eq,        // =
    StrictEq,  // ==
    NotEq,     // <>
    Lt,        // <
    Gt,        // >
    LtEq,      // <=
    GtEq,      // >=
    Plus,      // +
    Minus,     // -
    Star,      // *
    Slash,     // /
    Caret,     // ^
    Amp,       // &
    PlusEq,    // +=
    MinusEq,   // -=
    StarEq,    // *=
    SlashEq,   // /=
    AmpEq,     // &=
    Question,  // ?
    Colon,     // :
    Dot,       // .
    Comma,     // ,
    LParen,    // (
    RParen,    // )
    LBracket,  // [
    RBracket,  // ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum Au3TokenKind {
    /// `$name` (stored without leading `$`).
    Var(String),
    /// `@name` (stored without leading `@`).
    Macro(String),
    /// Identifier (function name, member name, etc.).
    Ident(String),
    /// Reserved keyword.
    Keyword(Au3Keyword),
    /// Integer literal `(value, is_int64)`.
    Int(i64, bool),
    /// Floating-point literal (`Double`).
    Float(f64),
    /// String literal with doubled-quote escapes decoded.
    String(String),
    /// Preprocessor or special directive `(name_without_hash, raw_arg)`.
    Directive(String, String),
    /// Operator or punctuation token.
    Op(Au3Op),
    /// Logical end-of-line.
    Newline,
    /// End of file.
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3Token {
    pub kind: Au3TokenKind,
    pub line: u32,
    pub column: u32,
}

/// Canonical directive names recognized by AutoIt 3.3.18.0 (without `#`).
pub const DIRECTIVES: &[&str] = &[
    "ce",
    "comments-end",
    "comments-start",
    "cs",
    "endregion",
    "forcedef",
    "forceref",
    "ignorefunc",
    "include",
    "include-once",
    "notrayicon",
    "onautoitstartregister",
    "pragma",
    "region",
    "requireadmin",
];

pub fn is_known_directive(name: &str) -> bool {
    let bare = name.strip_prefix('#').unwrap_or(name);
    DIRECTIVES
        .iter()
        .any(|d| d.eq_ignore_ascii_case(bare))
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_horiz_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\x0c')
}

/// Check if `slice` (starting at `#`) starts with a block-comment directive
/// (`#cs`, `#comments-start`, `#ce`, `#comments-end`) followed by a word boundary.
fn match_block_comment_tag(slice: &[u8]) -> Option<bool> {
    // Returns Some(true) for start, Some(false) for end.
    for &(tag, is_start) in &[
        (b"#comments-start".as_slice(), true),
        (b"#comments-end".as_slice(), false),
        (b"#cs".as_slice(), true),
        (b"#ce".as_slice(), false),
    ] {
        if slice.len() >= tag.len() && slice[..tag.len()].eq_ignore_ascii_case(tag) {
            let boundary = slice
                .get(tag.len())
                .map(|&b| is_horiz_ws(b) || matches!(b, b'\r' | b'\n' | b';'))
                .unwrap_or(true);
            if boundary {
                return Some(is_start);
            }
        }
    }
    None
}

/// Tokenize AutoIt v3.3.18.0 source text into logical-line tokens.
pub fn tokenize(source: &str) -> Result<Vec<Au3Token>, SyntaxError> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut pos: usize = 0;
    let mut line: u32 = 1;
    let mut line_start: usize = 0;
    let mut tokens: Vec<Au3Token> = Vec::new();
    let mut line_has_tokens = false;
    let mut at_line_start = true;
    let mut saw_horiz_ws = false;
    let mut comment_depth: usize = 0;

    while pos < len {
        let b = bytes[pos];

        // Inside `#cs` / `#comments-start` block comment: scan lines for nested `#cs`/`#ce`.
        if comment_depth > 0 {
            if at_line_start {
                while pos < len && is_horiz_ws(bytes[pos]) {
                    pos += 1;
                }
                if pos < len
                    && bytes[pos] == b'#'
                    && let Some(is_start) = match_block_comment_tag(&bytes[pos..])
                {
                    if is_start {
                        comment_depth += 1;
                    } else {
                        comment_depth -= 1;
                    }
                }
            }
            // Skip to end of current physical line.
            while pos < len && bytes[pos] != b'\n' {
                pos += 1;
            }
            if pos < len && bytes[pos] == b'\n' {
                pos += 1;
                line += 1;
                line_start = pos;
                at_line_start = true;
                saw_horiz_ws = false;
            }
            continue;
        }

        // Horizontal whitespace
        if is_horiz_ws(b) {
            saw_horiz_ws = true;
            pos += 1;
            continue;
        }

        // Carriage return
        if b == b'\r' {
            pos += 1;
            continue;
        }

        // Physical newline
        if b == b'\n' {
            if line_has_tokens {
                tokens.push(Au3Token {
                    kind: Au3TokenKind::Newline,
                    line,
                    column: (pos - line_start) as u32 + 1,
                });
                line_has_tokens = false;
            }
            pos += 1;
            line += 1;
            line_start = pos;
            at_line_start = true;
            saw_horiz_ws = false;
            continue;
        }

        // Line comment `;` (anywhere outside strings)
        if b == b';' {
            while pos < len && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }

        // Line continuation: whitespace + `_` + optional horizontal ws + optional `;...` + newline/EOF.
        if b == b'_' && saw_horiz_ws && !at_line_start {
            let mut look = pos + 1;
            while look < len && is_horiz_ws(bytes[look]) {
                look += 1;
            }
            if look < len && bytes[look] == b';' {
                while look < len && bytes[look] != b'\n' {
                    look += 1;
                }
            }
            if look < len && bytes[look] == b'\r' {
                look += 1;
            }
            if look >= len || bytes[look] == b'\n' {
                if look < len && bytes[look] == b'\n' {
                    pos = look + 1;
                    line += 1;
                    line_start = pos;
                } else {
                    pos = look;
                }
                at_line_start = true;
                saw_horiz_ws = true;
                // Keep `line_has_tokens` true so next physical line continues this logical line!
                continue;
            }
        }

        let col = (pos - line_start) as u32 + 1;

        // Preprocessor / block comment directive at start of physical line
        if b == b'#' && at_line_start {
            if let Some(is_start) = match_block_comment_tag(&bytes[pos..]) {
                if is_start {
                    comment_depth = 1;
                    // Skip rest of `#cs` line
                    while pos < len && bytes[pos] != b'\n' {
                        pos += 1;
                    }
                    if pos < len && bytes[pos] == b'\n' {
                        pos += 1;
                        line += 1;
                        line_start = pos;
                        at_line_start = true;
                        saw_horiz_ws = false;
                    }
                    continue;
                } else {
                    return Err(SyntaxError {
                        message: "Unexpected #ce/#comments-end without matching #cs/#comments-start.".to_string(),
                        line,
                        column: col,
                    });
                }
            }
            let name_start = pos + 1;
            let mut end = name_start;
            while end < len && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'-' || bytes[end] == b'_') {
                end += 1;
            }
            let dir_name = source[name_start..end].to_string();
            let mut rest_start = end;
            while rest_start < len && is_horiz_ws(bytes[rest_start]) {
                rest_start += 1;
            }
            let mut rest_end = rest_start;
            let mut in_dq = false;
            let mut in_sq = false;
            while rest_end < len && bytes[rest_end] != b'\n' && bytes[rest_end] != b'\r' {
                let c = bytes[rest_end];
                if c == b'"' && !in_sq {
                    in_dq = !in_dq;
                } else if c == b'\'' && !in_dq {
                    in_sq = !in_sq;
                } else if c == b';' && !in_dq && !in_sq {
                    break;
                }
                rest_end += 1;
            }
            let raw_arg = source[rest_start..rest_end].trim().to_string();
            // Advance past rest of line (including trailing comment)
            pos = rest_end;
            while pos < len && bytes[pos] != b'\n' {
                pos += 1;
            }
            tokens.push(Au3Token {
                kind: Au3TokenKind::Directive(dir_name, raw_arg),
                line,
                column: col,
            });
            line_has_tokens = true;
            at_line_start = false;
            saw_horiz_ws = false;
            continue;
        }

        at_line_start = false;
        saw_horiz_ws = false;

        // Variable `$name`
        if b == b'$' {
            let start = pos + 1;
            let mut end = start;
            while end < len && is_ident_continue(bytes[end]) {
                end += 1;
            }
            if end == start {
                return Err(SyntaxError {
                    message: "Missing variable name after '$'.".to_string(),
                    line,
                    column: col,
                });
            }
            tokens.push(Au3Token {
                kind: Au3TokenKind::Var(source[start..end].to_string()),
                line,
                column: col,
            });
            pos = end;
            line_has_tokens = true;
            continue;
        }

        // Macro `@name`
        if b == b'@' {
            let start = pos + 1;
            let mut end = start;
            while end < len && is_ident_continue(bytes[end]) {
                end += 1;
            }
            if end == start {
                return Err(SyntaxError {
                    message: "Missing macro name after '@'.".to_string(),
                    line,
                    column: col,
                });
            }
            tokens.push(Au3Token {
                kind: Au3TokenKind::Macro(source[start..end].to_string()),
                line,
                column: col,
            });
            pos = end;
            line_has_tokens = true;
            continue;
        }

        // String literal `"..."` or `'...'`
        if b == b'"' || b == b'\'' {
            let quote = b;
            pos += 1;
            let mut out = String::new();
            let mut closed = false;
            while pos < len {
                let c = bytes[pos];
                if c == b'\n' {
                    break;
                }
                if c == quote {
                    if pos + 1 < len && bytes[pos + 1] == quote {
                        out.push(quote as char);
                        pos += 2;
                        continue;
                    }
                    pos += 1;
                    closed = true;
                    break;
                }
                // Copy full UTF-8 char
                let ch = source[pos..].chars().next().unwrap();
                out.push(ch);
                pos += ch.len_utf8();
            }
            if !closed {
                return Err(SyntaxError {
                    message: "Unterminated string.".to_string(),
                    line,
                    column: col,
                });
            }
            tokens.push(Au3Token {
                kind: Au3TokenKind::String(out),
                line,
                column: col,
            });
            line_has_tokens = true;
            continue;
        }

        // Number literal (hex `0x...`, int, or float including leading `.5`)
        if b.is_ascii_digit() || (b == b'.' && pos + 1 < len && bytes[pos + 1].is_ascii_digit()) {
            let start = pos;
            if b == b'0' && pos + 1 < len && matches!(bytes[pos + 1], b'x' | b'X') {
                pos += 2;
                let hex_start = pos;
                while pos < len && bytes[pos].is_ascii_hexdigit() {
                    pos += 1;
                }
                if pos == hex_start {
                    return Err(SyntaxError {
                        message: "Invalid hexadecimal literal.".to_string(),
                        line,
                        column: col,
                    });
                }
                let hex = &source[hex_start..pos];
                let raw = u64::from_str_radix(hex, 16).map_err(|_| SyntaxError {
                    message: format!("Hexadecimal literal out of range: 0x{hex}"),
                    line,
                    column: col,
                })?;
                // Measured on AutoIt 3.3.18.0: <= 8 hex digits (or fits u32) wraps as signed Int32;
                // > 8 hex digits produces Int64.
                let (val, is_i64) = if hex.len() <= 8 {
                    ((raw as u32) as i32 as i64, false)
                } else {
                    (raw as i64, true)
                };
                tokens.push(Au3Token {
                    kind: Au3TokenKind::Int(val, is_i64),
                    line,
                    column: col,
                });
                line_has_tokens = true;
                continue;
            }

            let mut is_float = false;
            if b == b'.' {
                is_float = true;
                pos += 1;
            }
            while pos < len && bytes[pos].is_ascii_digit() {
                pos += 1;
            }
            if !is_float && pos < len && bytes[pos] == b'.' {
                is_float = true;
                pos += 1;
                while pos < len && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
            }
            if pos < len && matches!(bytes[pos], b'e' | b'E') {
                let save = pos;
                pos += 1;
                if pos < len && matches!(bytes[pos], b'+' | b'-') {
                    pos += 1;
                }
                let exp_start = pos;
                while pos < len && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
                if pos > exp_start {
                    is_float = true;
                } else {
                    pos = save;
                }
            }
            let text = &source[start..pos];
            if is_float {
                let val = text.parse::<f64>().map_err(|_| SyntaxError {
                    message: format!("Invalid float literal: {text}"),
                    line,
                    column: col,
                })?;
                tokens.push(Au3Token {
                    kind: Au3TokenKind::Float(val),
                    line,
                    column: col,
                });
            } else if let Ok(val) = text.parse::<i64>() {
                let is_i64 = val < i64::from(i32::MIN) || val > i64::from(i32::MAX);
                tokens.push(Au3Token {
                    kind: Au3TokenKind::Int(val, is_i64),
                    line,
                    column: col,
                });
            } else {
                // Decimal integer larger than i64::MAX falls back to Double in AutoIt.
                let val = text.parse::<f64>().map_err(|_| SyntaxError {
                    message: format!("Invalid number literal: {text}"),
                    line,
                    column: col,
                })?;
                tokens.push(Au3Token {
                    kind: Au3TokenKind::Float(val),
                    line,
                    column: col,
                });
            }
            line_has_tokens = true;
            continue;
        }

        // Identifier or keyword
        if is_ident_start(b) {
            let start = pos;
            pos += 1;
            while pos < len && is_ident_continue(bytes[pos]) {
                pos += 1;
            }
            let word = &source[start..pos];
            let kind = match Au3Keyword::from_ident(word) {
                Some(kw) => Au3TokenKind::Keyword(kw),
                None => Au3TokenKind::Ident(word.to_string()),
            };
            tokens.push(Au3Token {
                kind,
                line,
                column: col,
            });
            line_has_tokens = true;
            continue;
        }

        // Two-character and single-character operators
        let next = bytes.get(pos + 1).copied();
        let (op, advance) = match (b, next) {
            (b'=', Some(b'=')) => (Au3Op::StrictEq, 2),
            (b'<', Some(b'>')) => (Au3Op::NotEq, 2),
            (b'<', Some(b'=')) => (Au3Op::LtEq, 2),
            (b'>', Some(b'=')) => (Au3Op::GtEq, 2),
            (b'+', Some(b'=')) => (Au3Op::PlusEq, 2),
            (b'-', Some(b'=')) => (Au3Op::MinusEq, 2),
            (b'*', Some(b'=')) => (Au3Op::StarEq, 2),
            (b'/', Some(b'=')) => (Au3Op::SlashEq, 2),
            (b'&', Some(b'=')) => (Au3Op::AmpEq, 2),
            (b'=', _) => (Au3Op::Eq, 1),
            (b'<', _) => (Au3Op::Lt, 1),
            (b'>', _) => (Au3Op::Gt, 1),
            (b'+', _) => (Au3Op::Plus, 1),
            (b'-', _) => (Au3Op::Minus, 1),
            (b'*', _) => (Au3Op::Star, 1),
            (b'/', _) => (Au3Op::Slash, 1),
            (b'^', _) => (Au3Op::Caret, 1),
            (b'&', _) => (Au3Op::Amp, 1),
            (b'?', _) => (Au3Op::Question, 1),
            (b':', _) => (Au3Op::Colon, 1),
            (b'.', _) => (Au3Op::Dot, 1),
            (b',', _) => (Au3Op::Comma, 1),
            (b'(', _) => (Au3Op::LParen, 1),
            (b')', _) => (Au3Op::RParen, 1),
            (b'[', _) => (Au3Op::LBracket, 1),
            (b']', _) => (Au3Op::RBracket, 1),
            _ => {
                let ch = source[pos..].chars().next().unwrap_or('?');
                return Err(SyntaxError {
                    message: format!("Illegal character in AutoIt script: '{ch}'."),
                    line,
                    column: col,
                });
            }
        };
        tokens.push(Au3Token {
            kind: Au3TokenKind::Op(op),
            line,
            column: col,
        });
        pos += advance;
        line_has_tokens = true;
    }

    tokens.push(Au3Token {
        kind: Au3TokenKind::Eof,
        line,
        column: (pos - line_start) as u32 + 1,
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_block_comments_and_line_continuation() {
        // Measured on AutoIt 3.3.18.0
        let src = "\
#cs outer
  #cs inner
  #ce end inner
#ce end outer
Local $x = 1 + _ ; trailing comment
    2
";
        let toks = tokenize(src).expect("lexes");
        let kinds: Vec<&Au3TokenKind> = toks.iter().map(|t| &t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                &Au3TokenKind::Keyword(Au3Keyword::Local),
                &Au3TokenKind::Var("x".to_string()),
                &Au3TokenKind::Op(Au3Op::Eq),
                &Au3TokenKind::Int(1, false),
                &Au3TokenKind::Op(Au3Op::Plus),
                &Au3TokenKind::Int(2, false),
                &Au3TokenKind::Newline,
                &Au3TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn hex_int32_wrap_and_int64_promotion() {
        // Measured on AutoIt 3.3.18.0: 0x80000000 -> Int32(-2147483648), 0xFFFFFFFF -> Int32(-1),
        // 0x100000000 -> Int64(4294967296).
        let toks = tokenize("0xFF 0x80000000 0xFFFFFFFF 0x100000000").expect("lexes");
        assert_eq!(toks[0].kind, Au3TokenKind::Int(255, false));
        assert_eq!(toks[1].kind, Au3TokenKind::Int(-2147483648, false));
        assert_eq!(toks[2].kind, Au3TokenKind::Int(-1, false));
        assert_eq!(toks[3].kind, Au3TokenKind::Int(4294967296, true));
    }

    #[test]
    fn strings_macros_and_directives() {
        let toks = tokenize("#include <Array.au3>\nConsoleWrite(\"a\"\"b\" & 'c''d' & @CRLF)\n")
            .expect("lexes");
        assert_eq!(
            toks[0].kind,
            Au3TokenKind::Directive("include".to_string(), "<Array.au3>".to_string())
        );
        assert_eq!(toks[2].kind, Au3TokenKind::Ident("ConsoleWrite".to_string()));
        assert_eq!(toks[4].kind, Au3TokenKind::String("a\"b".to_string()));
        assert_eq!(toks[6].kind, Au3TokenKind::String("c'd".to_string()));
        assert_eq!(toks[8].kind, Au3TokenKind::Macro("CRLF".to_string()));
    }
}
