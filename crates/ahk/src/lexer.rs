//! The lexer: source text in, tokens out.
//!
//! A port of the lexer of the archived Python implementation
//! (`../archived/ahk-python`), which is the reference and the one that was
//! verified against the lab box. The two are meant to agree on every
//! input, and the test suite in this crate says so.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// A name: `Send`, `x`, `invoice`.
    Name,
    /// A keyword: the same words, in the places where they mean something.
    Keyword,
    /// A number: `42`, `3.5`.
    Number,
    /// A string: the text between the quotes.
    String,
    /// A text whose quote is not closed: the text that was read, and the
    /// place where the quote was.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// has no texts in the line of a command, and the quote that is not
    /// closed there is not an error: the `FileAppend, "abc, *` writes the
    /// text `"abc`. The parser refuses the text when it reads it as an
    /// expression.
    UnclosedText,
    /// An operator or a punctuation mark.
    Op,
    /// A directive: a name that begins with a hash.
    Directive,
    /// The end of a line.
    Newline,
    /// The end of the source.
    Eof,
}

/// One token, with the place it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub value: String,
    pub line: u32,
    pub column: u32,
    /// Whether a space came before this token.
    ///
    /// The dot is the reason: a dot with a space on both sides joins two
    /// values, and a dot with no space before it reaches into a value.
    /// The two are the same character and only the space tells them
    /// apart.
    pub spaced: bool,
    /// The quote of the text, when the token is one.
    ///
    /// Measured on the binary of v2.0.19: a text is between
    /// double quotes or between single quotes, and the source of the script
    /// keeps the quote that was written: `Goto 'done'` looks for a label
    /// that is called `'done'`, with the quotes.
    pub quote: Option<char>,
}

/// The words the language gives a meaning to.
///
/// The operators that are words are here too: `and`, `or`, `not` and
/// `is` are operators and not synonyms of the symbols. `in` and
/// `contains` are reserved for a future of v2 and do nothing yet, but
/// they are reserved: a script cannot use them as names.
///
/// Measured on the binary of v2.0.19: three of the words
/// that the tree knew are not words of the dialect. The `elseif` is a
/// name -- the branch of an `if` is written with two words, `else if` --
/// and the `default` and the `extends` are names too: the label of the
/// default case of a switch and the base of a class are told apart by
/// what comes with them, and not by the word itself.
pub const KEYWORDS: &[&str] = &[
    "if", "else", "switch", "case", "return", "exitapp", "while", "until", "loop", "try", "catch",
    "finally", "throw", "for", "break", "continue", "goto", "true", "false", "and", "or", "not",
    "is", "in", "contains", "as", "class", "static", "global", "local", "super",
];

/// The reason of the refusal of a word that the language reserves.
///
/// Measured on the binary of v2.0.19: the reason belongs to
/// the word, and it is the same in every place where the word is refused.
/// The words that begin a statement say that the word may not be the name
/// of a variable; the words that are operators, the two that are the
/// values of the dialect and the `super` are a syntax error; and the words
/// that are reserved for a future of v2 say that they are reserved.
///
/// The `ExitApp` and the `Class` are apart: the first is a function of the
/// machine and the second is a class of the dialect, and neither of them
/// may be written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheRefusal {
    /// The word may not be the name of a variable.
    Variable,
    /// The word is a syntax error.
    Syntax,
    /// The word is reserved for a future of v2.
    Future,
    /// The word is the name of a function of the machine.
    Func,
    /// The word is the name of a class of the dialect.
    Class,
}

/// The end of the symbol of the v1 that carries a quote.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that the v1 refuses is the symbol that comes with the word, and the
/// symbol ends at the space, at the comma, at the bracket that closes, at
/// the point of a member, at the colon and at the operators.
fn the_end_of_a_symbol_that_carries_a_quote(chars: &[char], start: usize) -> usize {
    let mut end = start;
    while end < chars.len() && !the_character_ends_a_symbol(chars[end]) {
        end += 1;
    }
    end
}

/// The symbol of the v1 that carries a quote, with the escapes expanded.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name
/// that carries a quote is the symbol that comes with the word, and the
/// escapes of the symbol are expanded: the `a"b`c` is the name "a"bc", and
/// the `a`b"c` is the name "a<backspace>"c".
///
/// The name that comes before the quote is the name that the escape made,
/// and the part of the symbol that comes after the quote carries its own
/// escapes, which are expanded too.
fn the_symbol_that_carries_a_quote(
    chars: &[char],
    quote: usize,
    end: usize,
    name: &TheNameWithTheEscape,
    escape: char,
    dialect: &'static dyn crate::dialect::Dialect,
) -> String {
    let mut word = name.name.clone();
    let mut characters = chars[quote..end].iter().copied();
    while let Some(character) = characters.next() {
        if character == escape && dialect.the_escape_may_be_in_a_name() {
            match characters.next() {
                Some(next) => word.push(dialect.the_escape_of_the_dialect(next)),
                None => word.push(escape),
            }
            continue;
        }
        word.push(character);
    }
    word
}

/// Whether the character ends the symbol of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a"b", y` is the symbol `a"b"` and the `a"b")` is the symbol `a"b"`,
/// and the `a"b"x` is the symbol `a"b"x`.
fn the_character_ends_a_symbol(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            ',' | ')'
                | '}'
                | '{'
                | ':'
                | '.'
                | ';'
                | '='
                | '!'
                | '<'
                | '>'
                | '&'
                | '|'
                | '^'
                | '+'
                | '-'
                | '*'
                | '/'
                | '%'
                | '~'
                | '?'
                | '('
                | '['
        )
}

/// Whether the character ends the symbol of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// symbol of the v1 ends at the space and at the punctuation: the `;c` of
/// the `x := 1;c` is the symbol, and the `;` of the `x := 1;(c)` is one.
/// The point, the semicolon, the percent sign, the quotes and the marks are
/// a part of it: the `;c.` of the `x := 1;c.` is the symbol.
pub fn the_character_ends_the_symbol_of_the_v1(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            ',' | ')'
                | '('
                | '}'
                | '{'
                | ']'
                | '['
                | ':'
                | '='
                | '!'
                | '<'
                | '>'
                | '&'
                | '|'
                | '^'
                | '+'
                | '-'
                | '*'
                | '/'
                | '~'
                | '?'
        )
}

/// The source of a text, the way the script wrote it.
///
/// The text of the v1 is between double quotes, and the quote that was
/// written is a part of the source of it.
fn the_source_of_a_text(chars: &[char], start: usize) -> String {
    let mut end = start + 1;
    while end < chars.len() && chars[end] != '"' && chars[end] != '\n' {
        end += 1;
    }
    if end < chars.len() && chars[end] == '"' {
        end += 1;
    }
    chars[start..end].iter().collect()
}

/// The reason of the refusal of a word, when the language reserves it.
///
/// The word is the one as the script wrote it, and the reason is the one
/// that the binary of v2 gives. A word that is not in the table is a name,
/// and the `elseif`, the `default` and the `extends` are names.
pub fn the_refusal_of_a_word(word: &str) -> Option<TheRefusal> {
    let word = word.to_lowercase();
    Some(match word.as_str() {
        "if" | "else" | "switch" | "case" | "return" | "while" | "until" | "loop" | "try"
        | "catch" | "finally" | "throw" | "for" | "break" | "continue" | "goto" | "static"
        | "global" | "local" => TheRefusal::Variable,
        "not" | "and" | "or" | "is" | "true" | "false" | "super" => TheRefusal::Syntax,
        "in" | "contains" | "as" => TheRefusal::Future,
        "exitapp" => TheRefusal::Func,
        "class" => TheRefusal::Class,
        _ => return None,
    })
}

/// The operators, longest first so that `:=` wins over `:`.
///
/// The list is the whole of v2's symbolic operators. The order matters
/// in one more way: `++` and `--` are not matched right after a number,
/// because `5--3` is a subtraction and not a decrement of a literal.
///
/// Measured on the binary of v2.0.19: the table of the v2
/// has `===`, and its lexer does not match it: the three signs are the `==`
/// and the `=` of the assignment, and the script is refused with a missing
/// operand.
const OPERATORS: &[&str] = &[
    ">>>=", "<<=", "//=", ">>=", ":=", "+=", "-=", "*=", "/=", ".=", "|=", "^=", "&=", "~=", "!==",
    "==", "!=", "<=", ">=", "&&", "||", "??", "**", "//", "<<", ">>>", ">>", "++", "--", "::",
    "=>", "=", "<", ">", "+", "-", "*", "%", "/", ".", "(", ")", ",", "{", "}", "[", "]", "!", ":",
    "?", "&", "|", "^", "~",
];

/// The operators of the dialect, the longest first so that the longest match
/// wins.
///
/// The v1 knows the `<>`, which is the `!=` of the v2, and the v2 does not
/// know it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02.
/// Whether the line that begins at this place holds the two colons of a
/// hotkey before it ends.
///
/// Measured on the binary of v2.0.19: the `#` that begins a line
/// is the `#` of the Win modifier when the line carries the two colons of a
/// hotkey definition, and the `#` of a directive otherwise.
/// Whether the text of the line from this place to its end is blank.
///
/// Measured on the binary of v2.0.19: the line that begins the
/// replacement of a hotstring is the one that is `(` and nothing else, and a
/// `(` that has text after it on the line is the text of the hotstring.
/// Whether the text of a hotstring of the v2 opens a block of code.
///
/// Measured on the binary of v2.0.19: the `X` option executes
/// the replacement of the hotstring, and a replacement that ends with `{` is
/// a block that closes with a `}` on a line of its own (`:X:mf2::{`).
fn strip_hotstring_trailing_comment(s: &str) -> &str {
    let mut prev: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        if ch == ';' && matches!(prev, Some(' ' | '\t')) {
            return &s[..idx];
        }
        prev = Some(ch);
    }
    s
}

fn the_comment_at_in_section(line: &str) -> Option<usize> {
    let mut prev: Option<char> = None;
    let mut only_ws = true;
    for (idx, ch) in line.char_indices() {
        if ch == ';' && (only_ws || matches!(prev, Some(' ' | '\t'))) {
            return Some(idx);
        }
        if !matches!(ch, ' ' | '\t') {
            only_ws = false;
        }
        prev = Some(ch);
    }
    None
}

fn the_operator_continuation_after_the_line(
    chars: &[char],
    after_newline: usize,
) -> Option<(usize, u32, u32, Vec<usize>)> {
    let mut cursor = after_newline;
    let mut added_lines = 1u32;
    let mut line_starts = alloc::vec![after_newline];
    loop {
        let mut col = 1u32;
        while cursor < chars.len() && matches!(chars[cursor], ' ' | '\t' | '\r') {
            cursor += 1;
            col += 1;
        }
        if cursor >= chars.len() {
            return None;
        }
        if chars[cursor] == '\n' {
            cursor += 1;
            added_lines += 1;
            line_starts.push(cursor);
            continue;
        }
        if chars[cursor] == ';' {
            while cursor < chars.len() && chars[cursor] != '\n' {
                cursor += 1;
            }
            if cursor < chars.len() && chars[cursor] == '\n' {
                cursor += 1;
                added_lines += 1;
                line_starts.push(cursor);
                continue;
            }
            return None;
        }
        if chars[cursor] == '.'
            && chars
                .get(cursor + 1)
                .is_some_and(|c| matches!(c, ' ' | '\t' | '(' | '"'))
        {
            return Some((cursor, added_lines, col, line_starts));
        }
        return None;
    }
}

fn the_hotstring_of_the_v2_has_a_block(text: &str) -> bool {
    // Measured on the binary of v2.0.33: a hotstring opens a code block only
    // when its replacement after the second `::` is empty (with `{` on the
    // next line) or is a bare `{` (and not in Text `T` or Raw `R` mode). A
    // replacement like `(){` or `:T:a::{` is literal text, not a block.
    let text = text.trim_end();
    let Some((head, replacement)) = text.rsplit_once("::") else {
        return false;
    };
    let replacement = strip_hotstring_trailing_comment(replacement).trim();
    if replacement.is_empty() {
        return true;
    }
    if replacement != "{" {
        return false;
    }
    if let Some(rest) = head.strip_prefix(':')
        && let Some((options, _)) = rest.split_once(':') {
            let mut text_or_raw = false;
            let bytes = options.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                match bytes[i].to_ascii_uppercase() {
                    b'T' | b'R' => {
                        if bytes.get(i + 1) == Some(&b'0') {
                            text_or_raw = false;
                            i += 2;
                            continue;
                        }
                        text_or_raw = true;
                    }
                    b'X' => {
                        if bytes.get(i + 1) == Some(&b'0') {
                            i += 2;
                            continue;
                        }
                        text_or_raw = false;
                    }
                    _ => {}
                }
                i += 1;
            }
            if text_or_raw {
                return false;
            }
        }
    true
}
/// Whether the block that the text of a hotstring opens really follows it.
///
/// Measured on the binary of v2.0.19: the `X` hotstring whose
/// replacement ends with `{` carries its block on the lines that follow, and
/// the one whose replacement is empty carries the `{` on the line after it.
/// A replacement that is empty and has no `{` below is the failure "Hotkey or
/// hotstring is missing its opening brace.".
fn the_block_of_the_hotstring_follows(chars: &[char], text: &str, index: usize) -> bool {
    let text = strip_hotstring_trailing_comment(text).trim_end();
    if text.ends_with('{') {
        return true;
    }
    let mut at = index;
    while at < chars.len() {
        while at < chars.len() && matches!(chars[at], ' ' | '\t' | '\r' | '\n') {
            at += 1;
        }
        if at < chars.len() && chars[at] == ';' {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
            continue;
        }
        break;
    }
    at < chars.len() && chars[at] == '{'
}
fn the_rest_of_the_line_is_blank(chars: &[char], from: usize) -> bool {
    let mut at = from;
    while at < chars.len() && chars[at] != '\n' {
        if chars[at] != ' ' && chars[at] != '\t' && chars[at] != '\r' {
            return false;
        }
        at += 1;
    }
    true
}
fn the_line_from_has_the_two_colons(chars: &[char], from: usize) -> bool {
    let mut at = from;
    let mut quote: Option<char> = None;
    let mut prev: Option<char> = None;
    while at < chars.len() && chars[at] != '\n' {
        let ch = chars[at];
        if let Some(q) = quote {
            if ch == '`' {
                at += 2;
                prev = None;
                continue;
            }
            if ch == q {
                quote = None;
            }
            prev = Some(ch);
            at += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') && matches!(prev, None | Some(' ' | '\t')) {
            quote = Some(ch);
            prev = Some(ch);
            at += 1;
            continue;
        }
        if ch == ';' && at > from && matches!(chars[at - 1], ' ' | '\t') {
            return false;
        }
        if ch == ':' && chars.get(at + 1) == Some(&':') {
            return true;
        }
        prev = Some(ch);
        at += 1;
    }
    false
}

/// Whether the line is the hotkey whose name is the colon.
///
/// Measured on the binary of the v2.0.33: the `:::x` is a hotkey whose name
/// is the ":", and not a hotstring: the "::" of it is the separator of the
/// hotkey. The upstream says the same: the search of the separator of the
/// hotkey starts from the second character, "to support ':::' to define
/// colon as a hotkey".
///
/// The `::::x` is a hotstring though: the text that comes after the two
/// colons carries a pair of them.
fn the_line_is_the_hotkey_of_the_colon(chars: &[char], from: usize) -> bool {
    if chars.get(from) != Some(&':')
        || chars.get(from + 1) != Some(&':')
        || chars.get(from + 2) != Some(&':')
    {
        return false;
    }
    let mut at = from + 2;
    while at < chars.len() && chars[at] != '\n' {
        if chars[at] == ':' && chars.get(at + 1) == Some(&':') {
            return false;
        }
        at += 1;
    }
    true
}

#[derive(Clone)]
enum LineCode {
    Span(usize, usize),
    Owned(String),
}

impl LineCode {
    fn materialize(&self, chars: &[char]) -> String {
        match self {
            LineCode::Span(start, end) => {
                let mut text: String = chars[*start..*end].iter().collect();
                while text.ends_with(['\r', ' ', '\t']) {
                    text.pop();
                }
                text
            }
            LineCode::Owned(s) => s.clone(),
        }
    }
}

#[inline]
fn is_keyword_word(word: &str, dialect: &'static dyn crate::dialect::Dialect) -> bool {
    let bytes = word.as_bytes();
    if bytes.len() < 2 || bytes.len() > 8 || !word.is_ascii() {
        return false;
    }
    let mut buf = [0u8; 8];
    for (dst, &src) in buf.iter_mut().zip(bytes) {
        *dst = src.to_ascii_lowercase();
    }
    let lower = &buf[..bytes.len()];
    let is_kw = match bytes.len() {
        2 => matches!(lower, b"if" | b"or" | b"is" | b"in" | b"as"),
        3 => matches!(lower, b"for" | b"try" | b"and" | b"not"),
        4 => matches!(lower, b"else" | b"case" | b"loop" | b"true" | b"goto"),
        5 => matches!(
            lower,
            b"while" | b"until" | b"catch" | b"throw" | b"break" | b"false" | b"class" | b"local"
            | b"super"
        ),
        6 => matches!(lower, b"switch" | b"return" | b"static" | b"global"),
        7 => matches!(lower, b"finally" | b"exitapp"),
        8 => matches!(lower, b"contains" | b"continue"),
        _ => false,
    };
    if !is_kw {
        return false;
    }
    !(dialect.the_words_may_be_the_name_of_a_variable()
        && matches!(lower, b"is" | b"as" | b"in" | b"contains" | b"super"))
}

#[inline]
fn match_operator_at(
    chars: &[char],
    index: usize,
    before: bool,
    dialect: &'static dyn crate::dialect::Dialect,
    last_is_number: bool,
) -> Option<&'static str> {
    let c0 = *chars.get(index)?;
    let c1 = chars.get(index + 1).copied();
    let c2 = chars.get(index + 2).copied();
    let c3 = chars.get(index + 3).copied();
    let skip_incdec =
        !before && !dialect.the_increment_after_a_number_is_an_operator() && last_is_number;
    let op = match c0 {
        '>' => match (c1, c2, c3) {
            (Some('>'), Some('>'), Some('=')) => ">>>=",
            (Some('>'), Some('>'), _) => ">>>",
            (Some('>'), Some('='), _) => ">>=",
            (Some('>'), _, _) => ">>",
            (Some('='), _, _) => ">=",
            _ => ">",
        },
        '<' => match (c1, c2) {
            (Some('<'), Some('=')) => "<<=",
            (Some('<'), _) => "<<",
            (Some('='), _) => "<=",
            (Some('>'), _) if dialect.the_lexer_knows_the_legacy_operators() => "<>",
            _ => "<",
        },
        '/' => match (c1, c2) {
            (Some('/'), Some('=')) => "//=",
            (Some('/'), _) => "//",
            (Some('='), _) => "/=",
            _ => "/",
        },
        ':' => match c1 {
            Some('=') => ":=",
            Some(':') => "::",
            _ => ":",
        },
        '+' => match c1 {
            Some('=') => "+=",
            Some('+') if !skip_incdec => "++",
            _ => "+",
        },
        '-' => match c1 {
            Some('=') => "-=",
            Some('-') if !skip_incdec => "--",
            _ => "-",
        },
        '*' => match c1 {
            Some('=') => "*=",
            Some('*') => "**",
            _ => "*",
        },
        '.' => match c1 {
            Some('=') => ".=",
            _ => ".",
        },
        '|' => match c1 {
            Some('=') => "|=",
            Some('|') => "||",
            _ => "|",
        },
        '^' => match c1 {
            Some('=') => "^=",
            _ => "^",
        },
        '&' => match c1 {
            Some('=') => "&=",
            Some('&') => "&&",
            _ => "&",
        },
        '~' => match c1 {
            Some('=') => "~=",
            _ => "~",
        },
        '!' => match (c1, c2) {
            (Some('='), Some('=')) => "!==",
            (Some('~'), Some('=')) if dialect.policy().lexer.the_lexer_knows_the_null_assignment => "!~=",
            (Some('='), _) => "!=",
            _ => "!",
        },
        '=' => match c1 {
            Some('=') => "==",
            Some('>') if !dialect.is_the_v1() => "=>",
            _ => "=",
        },
        '?' => match (c1, c2) {
            (Some('?'), Some('=')) if dialect.policy().lexer.the_lexer_knows_the_null_assignment => "??=",
            (Some('?'), _) if !dialect.is_the_v1() => "??",
            _ => "?",
        },
        '%' => "%",
        '(' => "(",
        ')' => ")",
        ',' => ",",
        '{' => "{",
        '}' => "}",
        '[' => "[",
        ']' => "]",
        _ => return None,
    };
    Some(op)
}

/// The script does not parse.
#[derive(Clone, Debug)]
pub struct SyntaxError {
    pub message: String,
    pub line: u32,
    pub column: u32,
}

impl core::fmt::Display for SyntaxError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            formatter,
            "{} (line {}, column {})",
            self.message, self.line, self.column
        )
    }
}

#[cfg(feature = "std")]
impl std::error::Error for SyntaxError {}

impl SyntaxError {
    fn new(message: impl Into<String>, line: u32, column: u32) -> Self {
        Self {
            message: message.into(),
            line,
            column,
        }
    }
}

/// The directives of v2.
///
/// Measured on the binary of v2.0.19: these are the names
/// that the binary knows. A name that is not in the list is not a directive
/// at all: the line that holds it holds no action, and it is refused at the
/// load.
const THE_DIRECTIVES: [&str; 19] = [
    "clipboardtimeout",
    "dllload",
    "errorstdout",
    "hotif",
    "hotiftimeout",
    "hotstring",
    "include",
    "includeagain",
    "inputlevel",
    "maxthreads",
    "maxthreadsbuffer",
    "maxthreadsperhotkey",
    "notrayicon",
    "requires",
    "singleinstance",
    "suspendexempt",
    "usehook",
    "warn",
    "winactivateforce",
];

/// Whether the dialect knows the directive of this name.
///
/// The name is the one of the directive without the hash, and the case of
/// it does not matter.
pub fn carries_directive(name: &str) -> bool {
    THE_DIRECTIVES.contains(&name.to_lowercase().as_str())
}

/// Whether the character is a letter of a name.
///
/// Measured on the binary of v2.0.19: the byte order mark is
/// a letter of a name, and a name may begin with it.
///
/// Measured on the binary of v1.1.37.02: the "#", the "$" and
/// the "@" are letters of the name of a variable of the v1.
/// Measured on the binary of v1.1.37.02: every character beyond ASCII is a
/// letter of a name of the v1: the `« := 2` assigns the variable "«".
/// Measured on the binary of v2.0.33: every character beyond ASCII is a
/// letter of a name of the v2 too: the `★a★b★c()` is a function that the
/// official loads.
///
/// Measured on the binary of v1.1.37.02: the backslash is a letter of a
/// name of the v1: the `A\B := 1` is the name "A\B".
fn the_character_is_a_letter(character: char, marks: bool, backslash: bool) -> bool {
    character.is_alphabetic()
        || character == '_'
        || character == '\u{feff}'
        || character >= '\u{80}'
        || (marks && matches!(character, '#' | '$' | '@'))
        || (backslash && character == '\\')
}

/// Whether the character is a part of a name.
///
/// Measured on the binary of v2.0.19: the byte order mark is a
/// part of a name, and the name that begins with it is a name.
///
/// Measured on the binary of v2.0.33: the name of the v2 carries any
/// character that is not ASCII: the `★` of a name is a name, and so is
/// the `€`. The upstream says the same in its `IS_IDENTIFIER_CHAR`:
/// a character above the ASCII is one.
///
/// Measured on the binary of v1.1.37.02: the "#", the "$" and
/// the "@" are parts of the name of a variable of the v1.
///
/// Measured on the binary of v1.1.37.02: the backslash is a part of a name
/// of the v1: the `A\B := 1` is the name "A\B".
fn the_character_is_of_a_name(character: char, marks: bool, backslash: bool) -> bool {
    character.is_alphanumeric()
        || character == '_'
        || character == '\u{feff}'
        || character >= '\u{80}'
        || (marks && matches!(character, '#' | '$' | '@'))
        || (backslash && character == '\\')
}

/// The name that the script wrote, with the escape expanded.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the v1 may carry the escape, and the escape is expanded before the name is
/// looked at: the `a`c` is the name "ac", and the `a`b` is the name
/// "`a<backspace>`", which is not a legal name of a variable.
///
/// The escape that carries a space ends the name, the escape that carries an
/// operator is the operator that comes after the name, and the escape that
/// carries nothing is dropped: the `x := a` is the name "a".
struct TheNameWithTheEscape {
    /// The name, with the escape expanded.
    name: String,
    /// The place where the name ends.
    end: usize,
    /// The operator that the escape carries, when there is one.
    operator: Option<String>,
    /// The place of the escape that carries the operator.
    operator_at: usize,
}

/// The name that begins at the place, with the escape expanded.
fn the_name_with_the_escape(
    chars: &[char],
    start: usize,
    marks: bool,
    dialect: &'static dyn crate::dialect::Dialect,
    escape: char,
) -> TheNameWithTheEscape {
    let mut name = String::new();
    let mut index = start;
    let mut operator = None;
    let mut operator_at = start;
    // Measured on the binary of v1.1.37.02: the backslash is a letter of a
    // name of the v1, and the escape of the line may be the backslash: the
    // `#EscapeChar \` makes the backslash escape, and it is not a letter of
    // a name on the lines that follow it.
    let backslash = dialect.policy().lexer.the_backslash_is_a_letter_of_a_name && escape != '\\';
    while index < chars.len() {
        let character = chars[index];
        if the_character_is_of_a_name(character, marks, backslash) {
            name.push(character);
            index += 1;
            continue;
        }
        // In v1 (`marks == true`), `?` can appear inside variable names such as
        // `MoveMouse? = n` or `#equiv?V0 = N/A`. Guard against breaking ternary
        // expressions like `match?mid` (where `:` may be later or on next line)
        // by only accepting `?` when immediately followed by assignment/inc or
        // in `#name?tail` form with no ternary `:` on the same line.
        if marks && character == '?' {
            let mut has_colon_on_line = false;
            let mut in_quotes = false;
            let mut k = index + 1;
            while k < chars.len() && chars[k] != '\n' {
                if chars[k] == '"' {
                    in_quotes = !in_quotes;
                } else if !in_quotes && chars[k] == ':' && chars.get(k + 1) != Some(&'=') {
                    has_colon_on_line = true;
                    break;
                }
                k += 1;
            }
            let next_char = chars.get(index + 1).copied();
            let next_is_ident = next_char
                .is_some_and(|c| the_character_is_of_a_name(c, marks, backslash));
            let mut look = index + 1;
            while look < chars.len() && matches!(chars[look], ' ' | '\t') {
                look += 1;
            }
            let next_is_assign = match chars.get(look) {
                Some('=') => true,
                Some(':') if chars.get(look + 1) == Some(&'=') => true,
                Some('+' | '-')
                    if chars.get(look + 1) == Some(&chars[look])
                        || chars.get(look + 1) == Some(&'=') =>
                {
                    true
                }
                Some('*' | '/' | '.' | '&' | '|' | '^') if chars.get(look + 1) == Some(&'=') => {
                    true
                }
                _ => false,
            };
            if next_is_assign || (name.starts_with('#') && next_is_ident && !has_colon_on_line) {
                name.push(character);
                index += 1;
                continue;
            }
        }
        if character != escape || !dialect.the_escape_may_be_in_a_name() {
            break;
        }
        let Some(next) = chars.get(index + 1).copied() else {
            // The escape that carries nothing is dropped.
            index += 1;
            break;
        };
        if next == '\n' || next == '\r' {
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
            // the escape at the end of the line carries nothing: the line
            // ends there, and the escape is dropped. The `if (1) a`b`` is the
            // name "a<backspace>", and the `if (1) a`` is the name "a".
            index += 1;
            break;
        }
        let escape_at = index;
        index += 2;
        let expanded = dialect.the_escape_of_the_dialect(next);
        if expanded == ' ' || expanded == '\t' {
            // The escape that carries a space ends the name.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:
            // the escape that carries a space or a tab ends the name, and the
            // escape that carries a newline does not: the `x := a`n` is the
            // name "a\n", and it is refused with "The following variable name
            // contains an illegal character:" and that name.
            break;
        }
        if expanded == ',' {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the escape that carries a comma is a literal: the name ends
            // there, and the comma does not separate the parameters of a
            // command: the `FileAppend, a`,b, *` is the text "a,b".
            //
            // The comma is the operator that comes after the name, so that an
            // expression reads it as a comma -- measured on the binary of
            // v1.1.37.02: the `(1`, 2)` is 1, the `f(1`, 2)` passes two
            // arguments and the `{a: 1`, b: 2}` is an object of two
            // properties. The parser tells the two readings apart: it does not
            // cut a parameter of a command at a comma that an escape carries.
            operator = Some(",".to_string());
            operator_at = escape_at;
            break;
        }
        if OPERATORS.contains(&expanded.to_string().as_str())
            && !(expanded == '%' && dialect.the_escaped_percent_sign_is_a_literal())
        {
            // The escape that carries an operator is the operator that comes
            // after the name: the `x := 1`+2` is the sum of the two.
            operator = Some(expanded.to_string());
            operator_at = escape_at;
            break;
        }
        name.push(expanded);
    }
    TheNameWithTheEscape {
        name,
        end: index,
        operator,
        operator_at,
    }
}

/// The name of a script, the way v2 writes it in a message.
///
/// Measured on the binary of v2.0.19: the character that
/// cannot be written is a question mark.
pub(crate) fn the_name_of_a_message(name: &str) -> String {
    format!("{:?}", name.replace('\u{feff}', "?"))
}

/// The line of the script that holds the hash, from the hash.
///
/// Measured on the binary of v2.0.19: the text that is named
/// is the line from the hash, and the space at the end of it is not a part
/// of it.
fn the_line_of_the_hash(chars: &[char], start: usize) -> String {
    let mut end = start;
    while end < chars.len() && chars[end] != '\n' {
        end += 1;
    }
    chars[start..end]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// Whether the text of a line continues the line above it, the way the v2
/// reads it.
///
/// Measured on the binary of v2.0.19: a line that begins with an operator of
/// two values continues the line before it, and the increment and the
/// decrement are not among them. The words `and`, `or` and `is` are operators
/// as well.
fn the_line_continues_the_one_above_of_the_v2(text: &str) -> bool {
    let characters: Vec<char> = text.chars().collect();
    let Some(&first) = characters.first() else {
        return false;
    };
    if matches!(first, '+' | '-') && matches!(characters.get(1), Some('+') | Some('-')) {
        return false;
    }
    if matches!(
        first,
        '*' | '/' | '+' | '-' | '<' | '>' | '&' | '^' | '|' | '=' | '!' | '~' | '?' | '.' | ','
    ) {
        return true;
    }
    let word: String = characters
        .iter()
        .take_while(|character| the_character_is_of_a_name(**character, false, false))
        .collect();
    ["and", "or", "is"]
        .iter()
        .any(|name| word.eq_ignore_ascii_case(name))
}

/// The text of the logical line of a directive, the way the v2 names it.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the refusal of a
/// directive that is not one names the whole logical line -- the line of the
/// directive without its comment, a space and the text of every section that
/// follows it, and the lines that continue it, which are joined with a space:
/// the `#NoSuchDirective` with the section of a `body` is the
/// "#NoSuchDirective body", and with the `, x` of the next line it is the
/// "#NoSuchDirective body , x". The comment of a line of a section is a part
/// of the text, and the comment of the line of the directive and of the line
/// of the closing parenthesis is not.
///
/// The v1 does not read it: the v1 reads the merged line again, and the
/// refusal of it is the one of the parser.
fn the_text_of_the_logical_line_of_a_directive(
    chars: &[char],
    text_of_the_line: &str,
    at_the_end_of_the_line: usize,
    line: u32,
    dialect: &'static dyn crate::dialect::Dialect,
    the_escape_chars: &[char],
) -> String {
    let mut text = the_text_without_the_comment(text_of_the_line)
        .trim_end()
        .to_string();
    // The sections that follow the line: the text of every one of them is a
    // part of the text of the line.
    let mut at = at_the_end_of_the_line;
    let mut line_of_the_section = line;
    while at < chars.len() && chars[at] == '\n' {
        let Ok((Some((section, the_skipped_lines)), _)) = the_section_after_the_line(
            chars,
            at + 1,
            line_of_the_section + 1,
            dialect,
            the_escape_chars,
        ) else {
            break;
        };
        if !section.closed {
            break;
        }
        let mut tail = the_content_of_the_section(&section);
        tail.push_str(the_text_without_the_comment(&section.rest));
        let tail = tail.trim_end();
        if !tail.is_empty() {
            text.push(' ');
            text.push_str(tail);
        }
        at = section.end;
        line_of_the_section += the_skipped_lines + section.lines.len() as u32 + 2;
    }
    // The lines that continue it: the blank lines and the comment lines
    // between are of no account.
    while at < chars.len() && chars[at] == '\n' {
        let start = at + 1;
        let mut end = start;
        while end < chars.len() && chars[end] != '\n' {
            end += 1;
        }
        let next: String = chars[start..end].iter().collect();
        let trimmed = next.trim_matches([' ', '\t', '\r']);
        if trimmed.is_empty() || trimmed.starts_with(';') {
            at = end;
            continue;
        }
        let text_of_the_next =
            the_text_without_the_comment(next.trim_start_matches([' ', '\t'])).trim_end();
        if !the_line_continues_the_one_above_of_the_v2(text_of_the_next) {
            break;
        }
        if !text_of_the_next.is_empty() {
            text.push(' ');
            text.push_str(text_of_the_next);
        }
        at = end;
    }
    text
}

/// The refusal of the type or of the mode of the `#Warn`.
///
/// Measured on the binary of AutoHotkey v2.0.19: the text that
/// the refusal of the type names is the source of the line up to the comma --
/// "#Warn Nope" -- with the case that the script wrote, and the text that the
/// refusal of the mode names is the text that comes after the comma --
/// "StdOut, Extra". A type that is empty is not a type, and the text that
/// comes after the comma is the mode then: the "#Warn ,Nope" is a refusal of
/// the mode.
fn the_refusal_of_the_warn(
    dialect: &dyn crate::dialect::Dialect,
    chars: &[char],
    hash_at: usize,
    argument_at: usize,
    argument: &str,
    line: u32,
    column: u32,
) -> Result<(), SyntaxError> {
    if dialect.is_the_v1() {
        return the_refusal_of_the_warn_of_the_v1(
            dialect,
            chars,
            hash_at,
            argument_at,
            argument,
            line,
            column,
        );
    }
    let (kind, mode) = crate::warnings::the_parts_of_the_argument(argument);
    // In AutoHotkey v2.1+, `#Warn <Mode>` (e.g. `#Warn StdOut`) is shorthand
    // for `#Warn All, <Mode>`.
    if dialect.policy().parser.the_struct_keyword_is_known
        && mode.is_empty()
        && !kind.is_empty()
        && dialect.the_mode_of_the_warning(kind).is_some()
    {
        return Ok(());
    }
    if !kind.is_empty() && dialect.the_type_of_the_warning(kind).is_none() {
        let source = the_line_of_the_hash(chars, hash_at);
        let text = source
            .split(',')
            .next()
            .unwrap_or(source.as_str())
            .trim_end();
        let header = if dialect.policy().parser.the_struct_keyword_is_known {
            "Invalid parameter(s)."
        } else {
            "Parameter #1 invalid."
        };
        return Err(SyntaxError::new(
            format!("{header}\n     Specifically: {text}"),
            line,
            column,
        ));
    }
    if !mode.is_empty() && dialect.the_mode_of_the_warning(mode).is_none() {
        return Err(SyntaxError::new(
            format!("Parameter #2 invalid.\n     Specifically: {mode}"),
            line,
            column,
        ));
    }
    Ok(())
}

/// The refusal of the type or of the mode of the `#Warn` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 (`source/script.cpp`, the
/// `#Warn`): the parameter is the text that follows the name without the
/// whitespace at the start of it, without the delimiter that comes first and
/// without the whitespace that follows that delimiter. The first parameter is
/// the text up to the delimiter that comes next, and the second one is the
/// text that follows that delimiter, which is not cut at the delimiter that
/// comes after it. The refusal of the first parameter names the line of the
/// directive up to the end of that parameter -- the `#Warn, Bogus` is refused
/// with "Parameter #1 invalid." and the "#Warn, Bogus", and the
/// `#Warn, Bogus, x` with the "#Warn, Bogus" as well -- and the refusal of the
/// second one names the second parameter: the `#Warn All, Bogus, x` is refused
/// with "Parameter #2 invalid." and the "Bogus, x". A parameter that is empty
/// takes the default and is not a refusal.
fn the_refusal_of_the_warn_of_the_v1(
    dialect: &dyn crate::dialect::Dialect,
    chars: &[char],
    hash_at: usize,
    argument_at: usize,
    argument: &str,
    line: u32,
    column: u32,
) -> Result<(), SyntaxError> {
    let delimiter = ',';
    let mut text: Vec<char> = argument.chars().collect();
    while text.last() == Some(&'\r') {
        text.pop();
    }
    let mut start = 0;
    while start < text.len() && text[start].is_whitespace() {
        start += 1;
    }
    if text.get(start) == Some(&delimiter) {
        start += 1;
    }
    while start < text.len() && text[start].is_whitespace() {
        start += 1;
    }
    let mut end = start;
    while end < text.len() && text[end] != delimiter {
        end += 1;
    }
    let mut first_end = end;
    while first_end > start && text[first_end - 1].is_whitespace() {
        first_end -= 1;
    }
    let first: String = text[start..first_end].iter().collect();
    let mut second_start = if end < text.len() { end + 1 } else { end };
    while second_start < text.len() && text[second_start].is_whitespace() {
        second_start += 1;
    }
    let second: String = text[second_start..].iter().collect();
    if !first.is_empty() && dialect.the_type_of_the_warning(&first).is_none() {
        let source = the_source_of_the_chars(chars, hash_at, argument_at + first_end);
        return Err(SyntaxError::new(
            format!("Parameter #1 invalid.\n     Specifically: {source}"),
            line,
            column,
        ));
    }
    if !second.is_empty() && dialect.the_mode_of_the_warning(&second).is_none() {
        return Err(SyntaxError::new(
            format!("Parameter #2 invalid.\n     Specifically: {second}"),
            line,
            column,
        ));
    }
    Ok(())
}

/// The source of a part of the script, as it was written.
///
/// The text of the dialect is the line as the script wrote it, and the
/// lexer is the one that has it: the parser rebuilds it from the tokens,
/// and a text that is not closed has no token.
fn the_source_of_the_chars(chars: &[char], start: usize, end: usize) -> String {
    let start = start.min(end).min(chars.len());
    let end = end.min(chars.len());
    let mut text: String = chars[start..end].iter().collect();
    while text.ends_with([' ', '\t', '\r']) {
        text.pop();
    }
    text
}

/// The options of a continuation section.
///
/// Measured on the binary of v2.0.19: the options are on the
/// line of the opening parenthesis, they are separated by spaces, and the
/// option that v2 does not know is refused at the load.
/// Check for a v1 leading-comma continuation line inside an open quoted string.
fn the_comma_continuation_after_the_line(
    chars: &[char],
    after_newline: usize,
) -> Option<(usize, u32, u32, Vec<usize>)> {
    let mut cursor = after_newline;
    let mut added_lines = 1u32;
    let mut line_starts = alloc::vec![after_newline];
    loop {
        let mut col = 1u32;
        while cursor < chars.len() && matches!(chars[cursor], ' ' | '\t' | '\r') {
            cursor += 1;
            col += 1;
        }
        if cursor >= chars.len() {
            return None;
        }
        if chars[cursor] == '\n' {
            cursor += 1;
            added_lines += 1;
            line_starts.push(cursor);
            continue;
        }
        if chars[cursor] == ';' {
            while cursor < chars.len() && chars[cursor] != '\n' {
                cursor += 1;
            }
            if cursor < chars.len() && chars[cursor] == '\n' {
                cursor += 1;
                added_lines += 1;
                line_starts.push(cursor);
                continue;
            }
            return None;
        }
        if chars[cursor] == ',' {
            return Some((cursor, added_lines, col, line_starts));
        }
        return None;
    }
}

struct TheOptionsOfASection {
    /// The string that joins the lines of the section.
    ///
    /// `None` is the default: every line but the last is followed by a
    /// linefeed. `Some` with an empty string is the option `Join` and no
    /// string of its own.
    join: Option<String>,
    /// The leading whitespace of every line is removed.
    ltrim: bool,
    /// The removal of the leading whitespace that follows the indentation of
    /// the first line is off.
    ltrim0: bool,
    /// The trailing whitespace of every line is kept.
    rtrim0: bool,
    /// The comments of the lines are removed.
    comments: bool,
    /// The backtick is a literal.
    accent: bool,
    /// The commas of the lines are escaped, so that they are not the
    /// delimiters of the parameters of the command that the section joins.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, `literal_delimiters`): the default is on, and the option
    /// `,` turns it off.
    literal_delimiters: bool,
    /// The percent signs of the lines are escaped.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`script.cpp`, `literal_derefs`): the default is off, and the option `%`
    /// turns it on.
    literal_derefs: bool,
}

/// A continuation section: the lines between the parentheses.
///
/// Measured on the binary of v2.0.19: the section begins with a
/// parenthesis at the start of a line and ends with a parenthesis at the
/// start of a line, and the text that follows the closing parenthesis is
/// joined with the lines of the section.
struct TheSection {
    options: TheOptionsOfASection,
    /// The lines of the section, without the line terminators.
    lines: Vec<String>,
    /// The text that follows the closing parenthesis.
    rest: String,
    /// The index of the source after the closing parenthesis.
    end: usize,
    /// The index of the source of the text that follows the closing
    /// parenthesis.
    rest_at: usize,
    /// The index of the source after the line of the opening parenthesis.
    after: usize,
    /// Whether the section was closed.
    closed: bool,
}

/// The section that opens at the line that begins at `start`, if there is one.
///
/// Measured on the binary of v2.0.19: the section begins with a
/// parenthesis at the start of a line. The line is an expression and not a
/// section when it carries a parenthesis of its own after the opening one --
/// the string of the option `Join` is the only one that may carry one.
fn the_section_at(
    chars: &[char],
    start: usize,
    line: u32,
    dialect: &'static dyn crate::dialect::Dialect,
    escape: char,
) -> Result<Option<TheSection>, SyntaxError> {
    let mut index = start;
    while matches!(chars.get(index), Some(' ') | Some('\t')) {
        index += 1;
    }
    if chars.get(index) != Some(&'(') {
        return Ok(None);
    }
    // Measured on the binary of v1.1.37.02 (and upstream source/script.cpp):
    // lines starting with `(:` or `(::` (such as the hotkey `(::Run Notepad`)
    // are labels or hotkeys, not continuation sections.
    if chars.get(index + 1) == Some(&':') {
        return Ok(None);
    }
    let column = (index - start + 1) as u32;
    index += 1;
    // The end of the line of the opening parenthesis.
    let mut end_of_the_line = index;
    while end_of_the_line < chars.len() && chars[end_of_the_line] != '\n' {
        end_of_the_line += 1;
    }
    let mut text_of_the_options: String = chars[index..end_of_the_line].iter().collect();
    // The end of the line is not a part of the options: the carriage return
    // of a text of Windows is the end of the line and not an option.
    text_of_the_options = text_of_the_options.trim_end_matches('\r').to_string();
    // The comment of the line ends the options.
    if let Some(at) = the_comment_at_in_section(&text_of_the_options) {
        text_of_the_options.truncate(at);
    }
    let trimmed_options = text_of_the_options.trim_end_matches([' ', '\t']);
    if trimmed_options.ends_with(':')
        && !trimmed_options
            .split([' ', '\t'])
            .next_back()
            .is_some_and(|last| last.get(..4).is_some_and(|head| head.eq_ignore_ascii_case("join")))
    {
        return Ok(None);
    }
    // The options of the section.
    let mut options = TheOptionsOfASection {
        join: None,
        ltrim: false,
        ltrim0: false,
        rtrim0: false,
        comments: false,
        accent: false,
        literal_delimiters: true,
        literal_derefs: false,
    };
    let mut the_join = String::new();
    let mut the_join_is_there = false;
    let mut an_option_is_not_known: Option<String> = None;
    let mut a_paren_is_in_the_line = false;
    for option in text_of_the_options.split([' ', '\t']) {
        if option.is_empty() {
            continue;
        }
        // The option `Join` takes the string that follows its name.
        let (name, argument) = match option.get(..4) {
            Some(head) if head.eq_ignore_ascii_case("join") => ("join", Some(&option[4..])),
            _ => (option, None),
        };
        // The parenthesis of the line: the line is an expression and not a
        // section when it carries one.
        let text = argument.unwrap_or(option);
        if text.contains('(') || text.contains(')') {
            a_paren_is_in_the_line = true;
        }
        match name.to_lowercase().as_str() {
            "join" => {
                the_join_is_there = true;
                the_join = argument.unwrap_or("").to_string();
            }
            "ltrim" => options.ltrim = true,
            "ltrim0" => options.ltrim0 = true,
            "rtrim0" => options.rtrim0 = true,
            "comments" | "comment" | "com" | "c" => options.comments = true,
            // Measured on the binary of v1.1.37.02: the option that doubles the
            // escape is the backtick, and it doubles the escape character of
            // the line -- with a `#EscapeChar ^` the body `a^^b` of a section
            // that carries the option writes `a^^b`. An option that is the
            // escape character of the line is not that option, and the v1
            // ignores it: with a `#EscapeChar \` the section that carries the
            // option `\` writes the backspace of `a\b`.
            "`" => options.accent = true,
            // Measured on the binary of v1.1.37.02 and read in the source of
            // the v1 (`script.cpp`, the options of the section): the comma
            // turns the escaping of the commas off, and the percent sign turns
            // the escaping of the percent signs on. The v2 does not know them.
            "," if dialect.the_section_is_appended_without_a_space() => {
                options.literal_delimiters = false
            }
            "%" if dialect.the_section_is_appended_without_a_space() => options.literal_derefs = true,
            _ => {
                if an_option_is_not_known.is_none() {
                    an_option_is_not_known = Some(option.to_string());
                }
            }
        }
    }
    if a_paren_is_in_the_line {
        // The line is an expression: `(x.y)()` and the like.
        return Ok(None);
    }
    if let Some(option) = an_option_is_not_known {
        if dialect.the_section_is_appended_without_a_space() {
            // Measured on the binary of v1.1.37.02 and read in the source of
            // the v1: the option that the v1 does not know is ignored.
        } else {
            // Measured on the binary of v2.0.19: the option that
            // v2 does not know is named, and the script does not load.
            return Err(SyntaxError::new(
                format!("Invalid option.\n     Specifically: {option}"),
                line,
                column,
            ));
        }
    }
    if the_join_is_there {
        // Measured on the binary of v2.0.19: the string of the
        // option `Join` is at most fifteen characters long, and the rest of
        // it is not a part of the string. `(Join0123456789abcdefGHI` joins
        // with "0123456789abcde".
        let the_join: String = the_join.chars().take(15).collect();
        // Measured on the binary of v1.1.37.02: the escapes of the string of
        // the option `Join` are read with the escape character of the line,
        // and the option that doubles the escape does not protect it: the
        // `( ` Join\,` of a `#EscapeChar \` joins with a comma that separates
        // the parameters, and the `( ` Join`t` joins with a tab.
        options.join = Some(the_escapes_of_a_text(&the_join, false, dialect, escape));
    }
    // The lines of the section, until the line that closes it.
    let mut lines: Vec<String> = Vec::new();
    let mut rest = String::new();
    let mut rest_at = end_of_the_line;
    let mut end = chars.len();
    let mut closed = false;
    let mut cursor = end_of_the_line;
    while cursor < chars.len() {
        let mut start_of_the_line = cursor + 1;
        if chars.get(start_of_the_line) == Some(&'\r') {
            start_of_the_line += 1;
        }
        let mut end_of_the_line = start_of_the_line;
        while end_of_the_line < chars.len() && chars[end_of_the_line] != '\n' {
            end_of_the_line += 1;
        }
        let text: String = chars[start_of_the_line..end_of_the_line].iter().collect();
        let trimmed = text.trim_start_matches([' ', '\t']);
        if let Some(after_the_parenthesis) = trimmed.strip_prefix(')') {
            // The section is closed here, and the text that follows the
            // closing parenthesis is joined with the lines of the section.
            let leading_ws = text.len() - trimmed.len();
            rest = after_the_parenthesis.to_string();
            rest_at =
                start_of_the_line + leading_ws + (trimmed.len() - after_the_parenthesis.len());
            end = end_of_the_line;
            closed = true;
            break;
        }
        lines.push(text);
        cursor = end_of_the_line;
    }
    Ok(Some(TheSection {
        options,
        lines,
        rest,
        end,
        rest_at,
        after: (end_of_the_line + 1).min(chars.len()),
        closed,
    }))
}

/// The text of the lines of a section.
///
/// Measured on the binary of v2.0.19: the lines are joined with
/// the string of the option `Join` (a linefeed when there is none), the
/// trailing whitespace is removed, and the leading whitespace is removed as
/// the indentation of the first content line says -- unless the option
/// `LTrim` takes it all away or the option `LTrim0` keeps it. A line that
/// carries only a comment is not a line of the section at all: it
/// contributes nothing, not even the linefeed before it.
fn the_content_of_the_section(section: &TheSection) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in &section.lines {
        let mut text = line.clone();
        let mut a_comment_is_the_whole_line = false;
        if section.options.comments {
            // The comment of the line, and the whitespace before it, are of
            // no account.
            if let Some(at) = the_comment_at_in_section(&text) {
                text.truncate(at);
                while text.ends_with([' ', '\t']) {
                    text.pop();
                }
                a_comment_is_the_whole_line = text.trim().is_empty();
            }
        }
        if a_comment_is_the_whole_line {
            continue;
        }
        if !section.options.rtrim0 {
            while text.ends_with([' ', '\t', '\r']) {
                text.pop();
            }
        }
        lines.push(text);
    }
    // The indentation of the first line: the spaces or the tabs that come
    // first, and only that kind of them.
    let mut indentation = (0usize, ' ');
    if !section.options.ltrim && !section.options.ltrim0 {
        let first = lines.first().map(|line| line.as_str()).unwrap_or("");
        let spaces = first.chars().take_while(|c| *c == ' ').count();
        let tabs = first.chars().take_while(|c| *c == '\t').count();
        indentation = if spaces > 0 {
            (spaces, ' ')
        } else {
            (tabs, '\t')
        };
    }
    if indentation.0 > 0 {
        let (count, character) = indentation;
        for line in lines.iter_mut() {
            // A line that is indented less than the first one, or with the
            // wrong characters, is left as it is.
            if line.chars().take(count).all(|c| c == character) {
                *line = line.chars().skip(count).collect();
            }
        }
    }
    if section.options.ltrim {
        for line in lines.iter_mut() {
            *line = line.trim_start_matches([' ', '\t']).to_string();
        }
    }
    // The lines are joined with the string of the option `Join`.
    let join = match &section.options.join {
        Some(join) => join.clone(),
        None => "\n".to_string(),
    };
    let mut content = String::new();
    for (number, line) in lines.iter().enumerate() {
        if number > 0 {
            content.push_str(&join);
        }
        content.push_str(line);
    }
    content
}

/// The text of the lines of a section, the way the v1 reads them.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the merge of the section): the trailing whitespace of a line
/// goes away unless the option `RTrim0` keeps it, the leading whitespace goes
/// away only with the option `LTrim` -- the v1 does not take the indentation
/// of the first line away --, the lines are joined with the string of the
/// option `Join`, every comma of a line is escaped unless the option `,` says
/// otherwise, every percent sign is escaped with the option `%`, and the
/// escape character is doubled with the option `` ` ``.
fn the_content_of_the_section_of_the_v1(section: &TheSection, escape: char) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in &section.lines {
        let mut text = line.clone();
        let mut a_comment_is_the_whole_line = false;
        if section.options.comments
            && let Some(at) = the_comment_at_in_section(&text)
        {
            text.truncate(at);
            while text.ends_with([' ', '\t']) {
                text.pop();
            }
            a_comment_is_the_whole_line = text.trim().is_empty();
        }
        if a_comment_is_the_whole_line {
            continue;
        }
        if !section.options.rtrim0 {
            while text.ends_with([' ', '\t', '\r']) {
                text.pop();
            }
        }
        if section.options.ltrim {
            text = text.trim_start_matches([' ', '\t']).to_string();
        }
        // The escapes of the body: the delimiter first, so that the escape
        // that the delimiter carries is not doubled by the one of the escape
        // character. The escape character is the one of the line of the
        // section: measured on the binary of v1.1.37.02, with a
        // `#EscapeChar \` the comma of the body is escaped with the backslash.
        if section.options.accent {
            text = text.replace(escape, &format!("{escape}{escape}"));
        }
        if section.options.literal_derefs {
            text = text.replace('%', &format!("{escape}%"));
        }
        if section.options.literal_delimiters {
            text = text.replace(',', &format!("{escape},"));
        }
        lines.push(text);
    }
    // The lines are joined with the string of the option `Join`.
    let join = match &section.options.join {
        Some(join) => join.clone(),
        None => "\n".to_string(),
    };
    let mut content = String::new();
    for (number, line) in lines.iter().enumerate() {
        if number > 0 {
            content.push_str(&join);
        }
        content.push_str(line);
    }
    content
}

/// Whether the character is in the name of a hotkey.
///
/// The name of a hotkey of the v2 is the text of the line, and the marker
/// of it is the pair of colons that ends it. The characters of the name are
/// not the characters of an expression: the quote of the name is the key of
/// the quote, and the backtick of it is the escape of the character that
/// follows it.
///
/// Measured on the binary of the v2.0.33: the "CapsLock & '::" is a hotkey,
/// and the text of the action of it is a text.
///
/// The name is the text that comes before the first pair of colons of the
/// line, and it has to be the name of a hotkey: the line
/// `parts1 := SplitByMultiChar(text1, "::")` is a statement, and not a
/// hotkey, and the quote of it opens a text.
fn the_character_is_in_the_name_of_a_hotkey(
    chars: &[char],
    line_start: usize,
    index: usize,
    dialect: &'static dyn crate::dialect::Dialect,
) -> bool {
    let mut at = line_start;
    while at < chars.len() && chars[at] != '\n' {
        if chars[at] == ';' && at > line_start && matches!(chars[at - 1], ' ' | '\t') {
            return false;
        }
        if chars[at] == ':' && chars.get(at + 1) == Some(&':') {
            if index < at {
                if matches!(chars[index], '"' | '\'') && at == index + 1 {
                    let q = chars[index];
                    let mut count = 0usize;
                    let mut scan = at + 2;
                    while scan < chars.len() && chars[scan] != '\n' {
                        if chars[scan] == '`' {
                            scan += 2;
                            continue;
                        }
                        if chars[scan] == q {
                            count += 1;
                        }
                        scan += 1;
                    }
                    if count % 2 == 1 {
                        return false;
                    }
                }
                let name: String = chars[line_start..at].iter().collect();
                if dialect.policy().parser.the_hotkeys_are_labels {
                    return crate::v1::the_name_of_a_hotkey(name.trim()).is_some();
                }
                return crate::hotkeys::parse(
                    name.trim(),
                    dialect.policy().runtime.a_single_character_is_the_name_of_a_key,
                )
                .is_ok();
            }
            return false;
        }
        at += 1;
    }
    false
}

/// The escapes of a text.
///
/// Measured on the binary of v2.0.19: the backtick and the
/// character that follows are one escape, and the accent of a section turns
/// the backtick into a literal.
///
/// Measured on the binary of v1.1.37.02: the escape character is the one of
/// the line -- with a `#EscapeChar \` the `\t` of the string of the option
/// `Join` is a tab, and the backtick of that string is a literal one --, and
/// the escape that ends the string is dropped: the `( Join`` joins the lines
/// with nothing.
fn the_escapes_of_a_text(
    text: &str,
    accent: bool,
    dialect: &'static dyn crate::dialect::Dialect,
    escape: char,
) -> String {
    if accent {
        return text.to_string();
    }
    // The v1 is the dialect that appends a section to the line above it with
    // no separator, and it is the one that drops the escape that ends a text.
    let the_escape_at_the_end_is_dropped = dialect.the_section_is_appended_without_a_space();
    let mut result = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == escape {
            match characters.next() {
                Some(next) => result.push(dialect.the_escape_of_the_dialect(next)),
                None => {
                    if !the_escape_at_the_end_is_dropped {
                        result.push(escape);
                    }
                }
            }
            continue;
        }
        result.push(character);
    }
    result
}

/// The tokens of a line that a continuation section is merged with.
///
/// Measured on the binary of v2.0.19: the newlines of the
/// section are spaces in the merged line, a string of it may run from one
/// of its lines to the next, and the tokens of the whole line are the ones
/// of the text that was merged -- so an operator may be split across the
/// boundary.
fn the_tokens_of_a_merged_line(
    text: &str,
    dialect: &'static dyn crate::dialect::Dialect,
    line: u32,
    escape: char,
    comment_flag: &str,
    the_directive_is_read_by_the_parser: bool,
) -> Result<Vec<Token>, SyntaxError> {
    // The text of a merged line carries no directive of its own, and the escape
    // character and the comment flag in force for the line that it joins are
    // the ones of the text that is read again.
    //
    // Measured on the binary of v1.1.37.02: with the `#EscapeChar \`, a section
    // whose body is `a\b` writes the `a` and the backspace, and a body of
    // `` a`b `` writes the backtick -- the escape of the section is the one of
    // the line that it joins.
    let (mut tokens, _) = tokenize_the_source(
        text,
        dialect,
        true,
        Some(escape),
        Some(comment_flag),
        the_directive_is_read_by_the_parser,
    )
    .map_err(|mut error| {
        error.line = line;
        error
    })?;
    // The end of the text is not a token of the script.
    if tokens
        .last()
        .map(|token| token.kind == TokenKind::Eof)
        .unwrap_or(false)
    {
        tokens.pop();
    }
    for token in tokens.iter_mut() {
        token.line = line;
    }
    Ok(tokens)
}

/// The section that opens at the line that comes after `from`, when the
/// blank lines and the comments between are of no account. Also returns the
/// character index reached (`checked_until`) so callers can memoize spans with
/// no continuation section.
///
/// Measured on the binary of v2.0.19: the section joins the
/// last line that has code, and the blank lines and the comment lines
/// between the two are not a part of it. The number of the lines that were
/// skipped is answered with the section: the lines of the script that the
/// section moved are the ones of the count.
fn the_section_after_the_line(
    chars: &[char],
    from: usize,
    line: u32,
    dialect: &'static dyn crate::dialect::Dialect,
    the_escape_chars: &[char],
) -> Result<(Option<(TheSection, u32)>, usize), SyntaxError> {
    let mut at = from;
    let mut skipped = 0u32;
    loop {
        let mut end_of_the_line = at;
        while end_of_the_line < chars.len() && chars[end_of_the_line] != '\n' {
            end_of_the_line += 1;
        }
        let mut trimmed_start = at;
        while trimmed_start < end_of_the_line
            && matches!(chars[trimmed_start], ' ' | '\t' | '\r')
        {
            trimmed_start += 1;
        }
        let mut trimmed_end = end_of_the_line;
        while trimmed_end > trimmed_start
            && matches!(chars[trimmed_end - 1], ' ' | '\t' | '\r')
        {
            trimmed_end -= 1;
        }
        if trimmed_start >= trimmed_end || chars[trimmed_start] == ';' {
            if end_of_the_line >= chars.len() {
                return Ok((None, chars.len()));
            }
            skipped += 1;
            at = end_of_the_line + 1;
            continue;
        }
        if trimmed_end - trimmed_start >= 2
            && chars[trimmed_start] == '/'
            && chars[trimmed_start + 1] == '*'
        {
            let start_offset = trimmed_start + 2;
            let mut close_pos: Option<usize> = None;
            let mut cur_line_end = end_of_the_line;
            if let Some(rel) = chars[start_offset..end_of_the_line]
                .windows(2)
                .position(|w| w == ['*', '/'])
            {
                close_pos = Some(start_offset + rel);
            } else {
                let mut cur_start = end_of_the_line + 1;
                while cur_start <= chars.len() {
                    skipped += 1;
                    let mut cur_end = cur_start;
                    while cur_end < chars.len() && chars[cur_end] != '\n' {
                        cur_end += 1;
                    }
                    let mut line_trimmed_start = cur_start;
                    while line_trimmed_start < cur_end
                        && matches!(chars[line_trimmed_start], ' ' | '\t' | '\r')
                    {
                        line_trimmed_start += 1;
                    }
                    let mut line_trimmed_end = cur_end;
                    while line_trimmed_end > line_trimmed_start
                        && matches!(chars[line_trimmed_end - 1], ' ' | '\t' | '\r')
                    {
                        line_trimmed_end -= 1;
                    }
                    if line_trimmed_end - line_trimmed_start >= 2
                        && chars[line_trimmed_start] == '*'
                        && chars[line_trimmed_start + 1] == '/'
                    {
                        close_pos = Some(line_trimmed_start);
                        cur_line_end = cur_end;
                        break;
                    }
                    if !dialect.is_the_v1()
                        && line_trimmed_end - line_trimmed_start >= 2
                        && chars[line_trimmed_end - 2] == '*'
                        && chars[line_trimmed_end - 1] == '/'
                    {
                        close_pos = Some(line_trimmed_end - 2);
                        cur_line_end = cur_end;
                        break;
                    }
                    if cur_end >= chars.len() {
                        return Ok((None, chars.len()));
                    }
                    cur_start = cur_end + 1;
                }
            }
            let Some(close) = close_pos else {
                return Ok((None, chars.len()));
            };
            at = close + 2;
            while at < cur_line_end && matches!(chars[at], ' ' | '\t' | '\r') {
                at += 1;
            }
            if at >= cur_line_end || chars[at] == ';' {
                if cur_line_end >= chars.len() {
                    return Ok((None, chars.len()));
                }
                skipped += 1;
                at = cur_line_end + 1;
                continue;
            }
        }
        let the_line_of_the_section = line + skipped;
        let escape = the_escape_chars
            .get((the_line_of_the_section as usize).saturating_sub(1))
            .copied()
            .unwrap_or('`');
        let section = the_section_at(chars, at, the_line_of_the_section, dialect, escape)?;
        return Ok((section.map(|section| (section, skipped)), at));
    }
}

/// The comment flag of each physical line of the source.
///
/// The `#CommentFlag` of the v1 changes the character that begins a
/// comment, and it changes it for the lines that follow it. Measured on
/// the binary of v1.1.37.02: the `#CommentFlag //` is
/// accepted and the `//` begins a comment after it.
///
/// The answer has one flag per line, the one in force when the line is
/// read; the line of the directive itself keeps the flag that was in
/// force before it. The v2 has no `#CommentFlag`, so every line of it
/// keeps the semicolon.
///
/// The answer is empty when the source has no directive of the name: the
/// caller reads the semicolon of every line without asking, and the walk
/// of the lines of a source of five megabytes is not worth it when the
/// answer is the same for every line.
pub(crate) fn advance_v1_comment_line<'a>(
    line: &'a str,
    in_block_comment: &mut bool,
) -> Option<&'a str> {
    let mut trimmed = line.trim_start();
    if *in_block_comment {
        let after_end = trimmed.strip_prefix("*/")?;
        *in_block_comment = false;
        trimmed = after_end.trim_start();
    }
    while let Some(after_open) = trimmed.strip_prefix("/*") {
        let Some(end) = after_open.find("*/") else {
            *in_block_comment = true;
            return None;
        };
        trimmed = after_open[end + 2..].trim_start();
    }
    Some(trimmed)
}

pub(crate) fn the_comment_flags_of_the_source(source: &str, dialect: &dyn crate::dialect::Dialect) -> Vec<String> {
    let mut flags: Vec<String> = Vec::new();
    let mut current = String::from(";");
    if !dialect.is_the_v1() {
        // The v2 does not change the comment flag: every line is the
        // semicolon, and the caller keeps the fast path.
        return flags;
    }
    if !the_source_has_the_directive(source, "#commentflag") {
        // The source has no directive of the name: every line keeps the
        // semicolon, and the caller keeps the fast path.
        return flags;
    }
    let mut in_block_comment = false;
    for line in source.lines() {
        flags.push(current.clone());
        let Some(trimmed) = advance_v1_comment_line(line, &mut in_block_comment) else {
            continue;
        };
        if !trimmed.starts_with('#') {
            // The directive is the only thing that changes the flag, and
            // it begins with the hash: the line has none, and it is not
            // worth a lower case of the whole of it.
            continue;
        }
        let lower = trimmed.to_lowercase();
        if let Some(rest) = lower.strip_prefix("#commentflag")
            && (rest.is_empty() || rest.starts_with([' ', '\t', ',']))
        {
            // The argument is the rest of the line, without the leading
            // comma, trailing active comment, or surrounding whitespace.
            let mut raw = trimmed["#commentflag".len()..].trim();
            raw = raw.strip_prefix(',').unwrap_or(raw).trim();
            if let Some(pos) = raw.find(&current)
                && (pos == 0 || matches!(raw.as_bytes()[pos - 1], b' ' | b'\t'))
            {
                raw = raw[..pos].trim();
            }
            if !raw.is_empty() {
                current = raw.to_string();
            }
        }
    }
    flags
}

/// Whether the source has the directive of the name in it.
///
/// The name of a directive of the v1 does not know its case, and the
/// directive is only one when it is at the start of a line: the answer
/// here is a question that is wider than the one of the directive, and the
/// walk of the lines answers it when the answer is yes.
pub(crate) fn the_source_has_the_directive(source: &str, name: &str) -> bool {
    let bytes = source.as_bytes();
    let name = name.as_bytes();
    if name.is_empty() || bytes.len() < name.len() {
        return false;
    }
    let first = name[0].to_ascii_lowercase();
    for at in 0..=bytes.len() - name.len() {
        if bytes[at].to_ascii_lowercase() == first
            && bytes[at..at + name.len()].eq_ignore_ascii_case(name)
        {
            return true;
        }
    }
    false
}

/// The escape character of each physical line of the source.
///
/// The `#EscapeChar` of the v1 changes the character that escapes, and it
/// changes it for the lines that follow it. Measured on the binary of
/// v1.1.37.02: the `#EscapeChar` with a backslash is accepted
/// and the backslash escapes after it.
///
/// The answer has one character per line, the one in force when the line
/// is read. The v2 has no `#EscapeChar`, so every line of it keeps the
/// backtick.
///
/// The answer is empty when the source has no directive of the name: the
/// caller reads the backtick of every line without asking.
pub(crate) fn the_escape_chars_of_the_source(source: &str, dialect: &dyn crate::dialect::Dialect) -> Vec<char> {
    let mut chars_of_the_lines: Vec<char> = Vec::new();
    let mut current = '`';
    if !dialect.is_the_v1() {
        return chars_of_the_lines;
    }
    if !the_source_has_the_directive(source, "#escapechar") {
        // The source has no directive of the name: every line keeps the
        // backtick, and the caller keeps the fast path.
        return chars_of_the_lines;
    }
    let mut in_block_comment = false;
    for line in source.lines() {
        chars_of_the_lines.push(current);
        let Some(trimmed) = advance_v1_comment_line(line, &mut in_block_comment) else {
            continue;
        };
        if !trimmed.starts_with('#') {
            // The directive is the only thing that changes the escape
            // character, and it begins with the hash.
            continue;
        }
        let lower = trimmed.to_lowercase();
        if let Some(rest) = lower.strip_prefix("#escapechar")
            && (rest.is_empty() || rest.starts_with([' ', '\t'])) {
                let argument = trimmed["#escapechar".len()..].trim();
                if let Some(first) = argument.chars().next() {
                    // Measured on the binary of v1.1.37.02: the `#EscapeChar ,`
                    // is not read as an escape character -- the `x = a,n` of
                    // the lines that follow it is the text "a,n" and the
                    // backtick still escapes -- and the `#EscapeChar %` is
                    // refused when the script loads.
                    if first != ',' && first != '%' {
                        current = first;
                    }
                }
            }
    }
    chars_of_the_lines
}

/// The text of a line without the comment that ends it.
///
/// Measured on the binary of v2.0.19: the comment of the line
/// that a section joins is of no account, and it is taken away with the
/// whitespace to its left. The comment begins at a semicolon that is at the
/// start of the line or that has a whitespace before it -- the quote that
/// the line carries does not protect the semicolon, which is why the text of
/// the line `Var := "a ; b"` is `Var := "a` when a section joins it.
fn the_text_without_the_comment(text: &str) -> &str {
    let mut previous = None;
    for (at, character) in text.char_indices() {
        if character == ';' && (at == 0 || matches!(previous, Some(' ') | Some('\t'))) {
            let mut end = at;
            while end > 0 && matches!(text.as_bytes().get(end - 1), Some(b' ') | Some(b'\t')) {
                end -= 1;
            }
            return &text[..end];
        }
        previous = Some(character);
    }
    text.trim_end_matches([' ', '\t', '\r'])
}

/// Whether the last character of a text is a name.
///
/// A name is a letter, a digit or an underscore: the text of a string ends
/// with a quote, and the quote is not a name.
fn the_last_character_is_a_name(text: &str) -> bool {
    match text.trim_end().chars().last() {
        Some(last) => the_character_is_of_a_name(last, false, false),
        None => false,
    }
}

/// Whether the first character of a text is a name.
fn the_first_character_is_a_name(text: &str) -> bool {
    match text.chars().next() {
        Some(first) => the_character_is_of_a_name(first, false, false),
        None => false,
    }
}

/// Whether the text of a line ends inside a quoted text.
///
/// Measured on the binary of v2.0.19: a line that ends inside
/// a quoted text takes the section as a part of that text, and the quotes
/// that the line carries are read again the way the text is read -- a quote
/// that is not closed is not the end of the text.
fn the_line_above_ends_inside_a_text(text: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '`' {
            // The escape of the dialect is the backtick: the character that
            // follows it is a part of the text and not a quote of it.
            characters.next();
            continue;
        }
        match quote {
            Some(open) => {
                if character == open {
                    quote = None;
                }
            }
            None => {
                if character == '"' || character == '\'' {
                    quote = Some(character);
                }
            }
        }
    }
    quote.is_some()
}

/// Whether the line that is being read has a token already.
///
/// The tokens are pushed in the order of the lines, and the line that is
/// being read is the last one: a token of it is there when the token that
/// was pushed last is of it.
///
/// The merge of a section is the one thing that moves the place: the tokens
/// of the line that the section joins are read again with the line of the
/// code above them, and the line that is being read is another one. The
/// answer is the same on both sides of the merge -- the tokens of the
/// merged line are of an older line, and the line that is being read has
/// no token of its own -- so the token that was pushed last answers for
/// the whole of the read.
fn the_line_has_a_token(tokens: &[Token], line: u32) -> bool {
    tokens.last().is_some_and(|token| token.line == line)
}

/// Turn the source into tokens.
///
/// A newline ends a statement. Inside a block the statements are separated
/// by newlines too, so the parser reads a block as a list of statements and
/// the newline is just a separator there as well.
pub fn tokenize(source: &str) -> Result<Vec<Token>, SyntaxError> {
    tokenize_with(source, crate::dialect::v2())
}

/// Turn the source into tokens, in the dialect of this name.
///
/// The directives are the ones of the dialect: a name that the dialect
/// does not know is not a directive at all, and the line that holds it
/// holds no action.
pub fn tokenize_with(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<Vec<Token>, SyntaxError> {
    Ok(tokenize_the_source(source, dialect, false, None, None, dialect.is_the_v1())?.0)
}

/// The merged text of physical lines that absorbed a continuation section,
/// paired with the 1-based line number of the opening line.
pub type MergedLines = Vec<(u32, String)>;

/// Turn the source into tokens and the merged text of any line that absorbed a
/// continuation section.
///
/// When a continuation section is merged onto the line above it, the tokens of
/// the merged line keep the line number of the opening line and columns into
/// the merged text. Returning the merged text lets the parser slice verbatim
/// command parameters from the merged line instead of the shorter physical line.
pub fn tokenize_with_lines(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
) -> Result<(Vec<Token>, MergedLines), SyntaxError> {
    tokenize_the_source(source, dialect, false, None, None, dialect.is_the_v1())
}

/// The tokens of a source, with the newlines being spaces when the flag is
/// set.
///
/// The text of a continuation section is merged with the line above it and
/// read again as one line: the newlines of the section are spaces in that
/// line, and a string of it may run from one of its lines to the next. The
/// flag is what tells the two readings apart, and the reading of a whole
/// script never sets it.
struct SourceTokenizer {
    dialect: &'static dyn crate::dialect::Dialect,
    the_newlines_join_the_line: bool,
    the_directive_is_read_by_the_parser: bool,
    chars: Vec<char>,
    marks: bool,
    tokens: Vec<Token>,
    open_delimiters: usize,
    merged_lines: MergedLines,
    index: usize,
    line: u32,
    column: u32,
    spaced: bool,
    the_starts_of_the_lines: Vec<usize>,
    the_line_with_code: Option<(u32, LineCode)>,
    hotkey_colon_line: Option<(usize, bool)>,
    the_token_start_of_the_line_with_code: usize,
    open_delimiters_at_line_with_code: usize,
    the_start_of_the_current_line: usize,
    the_start_of_the_current_line_tokens: usize,
    open_delimiters_at_line_start: usize,
    no_section_before: usize,
    a_section_was_merged: bool,
    the_hotstrings_read_code: bool,
    the_comment_flags: Vec<String>,
    the_escape_chars: Vec<char>,
}

impl SourceTokenizer {
    fn new(
        source: &str,
        dialect: &'static dyn crate::dialect::Dialect,
        the_newlines_join_the_line: bool,
        the_escape_char_of_the_text: Option<char>,
        the_comment_flag_of_the_text: Option<&str>,
        the_directive_is_read_by_the_parser: bool,
    ) -> Self {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let mut chars: Vec<char> = Vec::with_capacity(source.len());
        chars.extend(source.chars());
        let marks = dialect.accepts_a_hash_a_dollar_and_an_at_in_a_name();
        let tokens: Vec<Token> = Vec::with_capacity((chars.len() / 4).max(8));
        let mut the_starts_of_the_lines: Vec<usize> =
            Vec::with_capacity((chars.len() / 40).max(8));
        the_starts_of_the_lines.push(0);
        let the_comment_flags = match the_comment_flag_of_the_text {
            Some(flag) => vec![flag.to_string()],
            None => the_comment_flags_of_the_source(source, dialect),
        };
        let the_escape_chars = match the_escape_char_of_the_text {
            Some(escape) => vec![escape],
            None => the_escape_chars_of_the_source(source, dialect),
        };
        Self {
            dialect,
            the_newlines_join_the_line,
            the_directive_is_read_by_the_parser,
            chars,
            marks,
            tokens,
            open_delimiters: 0,
            merged_lines: Vec::new(),
            index: 0,
            line: 1,
            column: 1,
            spaced: false,
            the_starts_of_the_lines,
            the_line_with_code: None,
            hotkey_colon_line: None,
            the_token_start_of_the_line_with_code: 0,
            open_delimiters_at_line_with_code: 0,
            the_start_of_the_current_line: 0,
            the_start_of_the_current_line_tokens: 0,
            open_delimiters_at_line_start: 0,
            no_section_before: 0,
            a_section_was_merged: false,
            the_hotstrings_read_code: true,
            the_comment_flags,
            the_escape_chars,
        }
    }

    fn run(mut self) -> Result<(Vec<Token>, MergedLines), SyntaxError> {
        while self.index < self.chars.len() {
            let current = self.chars[self.index];
            let before = self.spaced;
            self.spaced = false;
            if current == '\n' {
                self.lex_newline_or_section(before)?;
                continue;
            }
            if current == ' ' || current == '\t' || current == '\r' {
                self.index += 1;
                self.column += 1;
                self.spaced = true;
                continue;
            }
            let leading_hash_is_v1_var =
                self.marks && current == '#' && self.leading_hash_is_v1_var();
            if current == '#'
                && (!self.marks
                    || (!the_line_has_a_token(&self.tokens, self.line) && !leading_hash_is_v1_var))
            {
                self.lex_directive_token(before)?;
                continue;
            }
            if current == '/' && self.chars.get(self.index + 1) == Some(&'*') {
                self.lex_block_comment();
                continue;
            }
            if self.try_lex_line_comment(current, before) {
                continue;
            }
            if current == ';' {
                self.tokens.push(Token {
                    kind: TokenKind::Op,
                    value: ";".into(),
                    line: self.line,
                    column: self.column,
                    spaced: before,
                    quote: None,
                });
                self.index += 1;
                self.column += 1;
                continue;
            }
            if current == '\'' && self.dialect.the_single_quote_is_not_a_text() {
                let (start_line, start_column) = (self.line, self.column);
                let mut end = self.index;
                while end < self.chars.len()
                    && !the_character_ends_the_symbol_of_the_v1(self.chars[end])
                {
                    end += 1;
                }
                let symbol: String = self.chars[self.index..end].iter().collect();
                self.column += (end - self.index) as u32;
                self.index = end;
                self.tokens.push(Token {
                    kind: TokenKind::Name,
                    value: symbol,
                    line: start_line,
                    column: start_column,
                    spaced: before,
                    quote: None,
                });
                continue;
            }
            if current == '"' || current == '\'' {
                self.lex_quoted_string_token(current, before)?;
                continue;
            }
            if current.is_ascii_digit()
                || (current == '.'
                    && the_point_begins_a_number(&self.chars, self.index, &self.tokens, before))
            {
                self.lex_number_token(before)?;
                continue;
            }
            let the_escape_of_the_line = self
                .the_escape_chars
                .get((self.line as usize).saturating_sub(1))
                .copied()
                .unwrap_or('`');
            let backslash = self.dialect.policy().lexer.the_backslash_is_a_letter_of_a_name
                && the_escape_of_the_line != '\\';
            let backtick_is_hotkey_key = current == the_escape_of_the_line
                && self.chars.get(self.index + 1) == Some(&':')
                && self.chars.get(self.index + 2) == Some(&':')
                && the_character_is_in_the_name_of_a_hotkey(
                    &self.chars,
                    self.the_start_of_the_current_line,
                    self.index,
                    self.dialect,
                );
            if backtick_is_hotkey_key {
                self.tokens.push(Token {
                    kind: TokenKind::Op,
                    value: current.to_string(),
                    line: self.line,
                    column: self.column,
                    spaced: before,
                    quote: None,
                });
                self.index += 1;
                self.column += 1;
                continue;
            }
            if current == the_escape_of_the_line
                && self.dialect.the_escape_may_be_in_a_name()
                && !self.dialect.the_escape_protects_the_quote_of_a_text()
                && self.chars.get(self.index + 1) == Some(&'"')
                && (self.the_newlines_join_the_line
                    || self
                        .tokens
                        .last()
                        .is_some_and(|t| t.line == self.line && t.kind == TokenKind::Op))
            {
                self.index += 1;
                self.column += 1;
                self.spaced = before;
                continue;
            }
            if the_character_is_a_letter(current, self.marks, backslash)
                || (current == the_escape_of_the_line && self.dialect.the_escape_may_be_in_a_name())
            {
                self.lex_identifier_or_escaped(the_escape_of_the_line, before);
                continue;
            }
            if current == ':'
                && self.tokens.len() == self.the_start_of_the_current_line_tokens
                && the_line_is_the_hotkey_of_the_colon(&self.chars, self.index)
            {
                self.tokens.push(Token {
                    kind: TokenKind::Op,
                    value: ":".into(),
                    line: self.line,
                    column: self.column,
                    spaced: before,
                    quote: None,
                });
                self.index += 1;
                self.column += 1;
                continue;
            }
            if self.dialect.policy().parser.the_hotstrings_are_of_the_v2
                && current == ':'
                && the_line_from_has_the_two_colons(&self.chars, self.index)
                && self.tokens.len() == self.the_start_of_the_current_line_tokens
            {
                self.lex_v2_hotstring(before);
                continue;
            }
            self.lex_operator_or_symbol(current, the_escape_of_the_line, before);
        }
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            value: String::new(),
            line: self.line,
            column: self.column,
            spaced: false,
            quote: None,
        });
        Ok((self.tokens, self.merged_lines))
    }

    fn lex_newline_or_section(&mut self, before: bool) -> Result<(), SyntaxError> {
        if self.the_newlines_join_the_line {
            self.index += 1;
            self.column += 1;
            self.spaced = true;
            return Ok(());
        }
        if self.tokens.len() > self.the_start_of_the_current_line_tokens && !self.a_section_was_merged
        {
            self.the_line_with_code = Some((
                self.line,
                LineCode::Span(self.the_start_of_the_current_line, self.index),
            ));
            self.the_token_start_of_the_line_with_code = self.the_start_of_the_current_line_tokens;
            self.open_delimiters_at_line_with_code = self.open_delimiters_at_line_start;
        }
        let section_match = if self.index + 1 < self.no_section_before {
            None
        } else {
            let (found, checked_until) = the_section_after_the_line(
                &self.chars,
                self.index + 1,
                self.line + 1,
                self.dialect,
                &self.the_escape_chars,
            )?;
            if found.is_none() {
                self.no_section_before = checked_until;
            }
            found
        };
        if let Some((section, the_skipped_lines)) = section_match {
            let the_line_above = self
                .the_line_with_code
                .as_ref()
                .map(|(num, code)| (*num, code.materialize(&self.chars)));
            let escape_of_the_section = self
                .the_escape_chars
                .get(((self.line + 1 + the_skipped_lines) as usize).saturating_sub(1))
                .copied()
                .unwrap_or('`');
            if let Some((the_number, text_of_the_line)) = &the_line_above {
                let the_number = *the_number;
                let the_hotstring_is_the_line_above = self
                    .tokens
                    .get(self.the_token_start_of_the_line_with_code)
                    .is_some_and(|token| {
                        token.kind == TokenKind::String
                            && token.quote.is_none()
                            && token.value.starts_with(':')
                            && token.value.contains("::")
                    })
                    && self.tokens.len() == self.the_token_start_of_the_line_with_code + 1
                    && (text_of_the_line.trim_end().ends_with("::")
                        || (self.the_hotstrings_read_code
                            && !strip_hotstring_trailing_comment(text_of_the_line)
                                .trim_end()
                                .ends_with('{')));
                if the_hotstring_is_the_line_above {
                    let content = if self.dialect.the_section_is_appended_without_a_space() {
                        the_content_of_the_section_of_the_v1(&section, escape_of_the_section)
                    } else {
                        the_content_of_the_section(&section)
                    };
                    if !section.closed {
                        let mut text =
                            the_text_without_the_comment(text_of_the_line).to_string();
                        text.push_str(&content);
                        return Err(SyntaxError::new(
                            format!("Missing \")\"\n     Specifically: {text}"),
                            the_number,
                            1,
                        ));
                    }
                    if let Some(tok) = self.tokens.last_mut() {
                        tok.value.push_str(&content);
                        tok.value.push_str(&section.rest);
                    }
                    self.index = section.end;
                    self.line += the_skipped_lines + section.lines.len() as u32 + 2;
                    self.column = 1;
                    self.a_section_was_merged = true;
                    return Ok(());
                }
                let the_directive_is_the_line_above = self
                    .tokens
                    .iter()
                    .skip(self.the_token_start_of_the_line_with_code)
                    .any(|token| token.kind == TokenKind::Directive);
                let the_v1_reads_the_merged_directive = the_directive_is_the_line_above
                    && self.dialect.the_section_is_appended_without_a_space();
                if the_directive_is_the_line_above && !the_v1_reads_the_merged_directive {
                    let content = if self.dialect.the_section_is_appended_without_a_space() {
                        the_content_of_the_section_of_the_v1(&section, escape_of_the_section)
                    } else {
                        the_content_of_the_section(&section)
                    };
                    if !section.closed && self.dialect.the_section_is_appended_without_a_space() {
                        let mut text =
                            the_text_without_the_comment(text_of_the_line).to_string();
                        text.push_str(&content);
                        return Err(SyntaxError::new(
                            format!("Missing \")\"\n     Specifically: {text}"),
                            the_number,
                            1,
                        ));
                    }
                    let mut argument = String::new();
                    if self
                        .tokens
                        .last()
                        .map(|token| {
                            token.kind == TokenKind::String && token.line == the_number
                        })
                        .unwrap_or(false)
                    {
                        argument = self.tokens.pop().map(|token| token.value).unwrap_or_default();
                    }
                    argument.push_str(&content);
                    argument.push_str(&section.rest);
                    self.tokens.push(Token {
                        kind: TokenKind::String,
                        value: argument,
                        line: the_number,
                        column: 1,
                        spaced: false,
                        quote: None,
                    });
                    self.index = section.end;
                    self.line += the_skipped_lines + section.lines.len() as u32 + 2;
                    self.column = 1;
                    self.a_section_was_merged = true;
                    return Ok(());
                }
                let text_of_the_line =
                    the_text_without_the_comment(text_of_the_line).to_string();
                let the_v1 = self.dialect.the_section_is_appended_without_a_space();
                let content = if the_v1 {
                    the_content_of_the_section_of_the_v1(&section, escape_of_the_section)
                } else {
                    the_content_of_the_section(&section)
                };
                let mut merged = text_of_the_line;
                let a_space = !the_v1
                    && !content.is_empty()
                    && !the_line_above_ends_inside_a_text(&merged)
                    && the_last_character_is_a_name(&merged)
                    && the_first_character_is_a_name(&content);
                if a_space {
                    merged.push(' ');
                }
                let v1_eq_sep = if the_v1 && content.starts_with('=') {
                    let trimmed = merged.trim_end_matches([' ', '\t']);
                    if let Some(without_eq) = trimmed.strip_suffix('=') {
                        let prev = without_eq.chars().next_back();
                        !matches!(
                            prev,
                            Some(':' | '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '.' | '&' | '|' | '^')
                        )
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !section.closed {
                    let mut text = merged;
                    if the_v1 {
                        text.push_str(&content);
                    } else {
                        let rest: String = self.chars[section.after.min(self.chars.len())..]
                            .iter()
                            .collect();
                        text.push_str(rest.trim_end_matches(['\r', '\n']));
                    }
                    return Err(SyntaxError::new(
                        format!("Missing \")\"\n     Specifically: {text}"),
                        the_number,
                        1,
                    ));
                }
                if v1_eq_sep {
                    merged.push(' ');
                }
                merged.push_str(&content);
                merged.push_str(&section.rest);
                self.tokens.truncate(self.the_token_start_of_the_line_with_code);
                self.open_delimiters = self.open_delimiters_at_line_with_code;
                let escape_of_the_line = self
                    .the_escape_chars
                    .get((the_number as usize).saturating_sub(1))
                    .copied()
                    .unwrap_or('`');
                let comment_flag_of_the_line = self
                    .the_comment_flags
                    .get((the_number as usize).saturating_sub(1))
                    .cloned()
                    .unwrap_or_else(|| ";".to_string());
                let the_merged_tokens = the_tokens_of_a_merged_line(
                    &merged,
                    self.dialect,
                    the_number,
                    escape_of_the_line,
                    &comment_flag_of_the_line,
                    the_v1_reads_the_merged_directive,
                )?;
                self.tokens.extend(the_merged_tokens);
                self.merged_lines.push((the_number, merged.clone()));
                self.the_line_with_code = Some((the_number, LineCode::Owned(merged)));
                self.the_start_of_the_current_line_tokens = self.the_token_start_of_the_line_with_code;
                self.open_delimiters_at_line_start = self.open_delimiters_at_line_with_code;
                self.a_section_was_merged = true;
                self.index = section.end;
                self.line += the_skipped_lines + section.lines.len() as u32 + 2;
                self.column = 1;
                return Ok(());
            }
        }
        self.tokens.push(Token {
            kind: TokenKind::Newline,
            value: "\n".into(),
            line: self.line,
            column: self.column,
            spaced: before,
            quote: None,
        });
        self.index += 1;
        self.line += 1;
        self.column = 1;
        self.the_starts_of_the_lines.push(self.index);
        self.the_start_of_the_current_line = self.index;
        self.the_start_of_the_current_line_tokens = self.tokens.len();
        self.open_delimiters_at_line_start = self.open_delimiters;
        self.a_section_was_merged = false;
        Ok(())
    }

    fn leading_hash_is_v1_var(&self) -> bool {
        let mut name_end = self.index + 1;
        while name_end < self.chars.len()
            && (the_character_is_of_a_name(self.chars[name_end], true, false)
                || self.chars[name_end] == '?')
        {
            name_end += 1;
        }
        let hash_name: String = self.chars[self.index + 1..name_end].iter().collect();
        let is_known_directive = matches!(
            hash_name.to_ascii_lowercase().as_str(),
            "if"
                | "ifwinactive"
                | "ifwinexist"
                | "ifwinnotactive"
                | "ifwinnotexist"
                | "iftimeout"
                | "include"
                | "includeagain"
                | "inputlevel"
                | "hotstring"
                | "ltrim"
                | "noenv"
                | "persistent"
                | "singleinstance"
                | "warn"
                | "usehook"
                | "installkeybdhook"
                | "installmousehook"
                | "maxthreads"
                | "maxthreadsperhotkey"
                | "maxhotkeysperinterval"
                | "hotkeyinterval"
                | "hotkeymodifiertimeout"
                | "menumaskkey"
                | "clipboardtimeout"
                | "commentflag"
                | "delimiter"
                | "derefchar"
                | "escapechar"
                | "errorstdout"
                | "keyhistory"
                | "maxmem"
                | "notrayicon"
                | "requires"
                | "winactivateforce"
                | "allowsamelinecomments"
        );
        let glued_call = self.chars.get(name_end) == Some(&'(')
            && !hash_name.to_ascii_lowercase().starts_with("if");
        if is_known_directive && !glued_call {
            false
        } else {
            let mut look = name_end;
            while look < self.chars.len() && matches!(self.chars[look], ' ' | '\t') {
                look += 1;
            }
            match self.chars.get(look) {
                Some(':' | '=' | '[' | '(') => true,
                Some('+' | '-')
                    if self.chars.get(look + 1) == Some(&self.chars[look])
                        || self.chars.get(look + 1) == Some(&'=') =>
                {
                    true
                }
                Some('.' | '*' | '/' | '&' | '|' | '^')
                    if self.chars.get(look + 1) == Some(&'=') || self.chars[look] == '.' =>
                {
                    true
                }
                _ => false,
            }
        }
    }

    fn lex_directive_token(&mut self, before: bool) -> Result<(), SyntaxError> {
        if self.tokens.len() == self.the_start_of_the_current_line_tokens
            && the_line_from_has_the_two_colons(&self.chars, self.index)
        {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: "#".into(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return Ok(());
        }
        let only_closing_braces = self
            .tokens
            .iter()
            .rev()
            .take_while(|t| t.line == self.line)
            .all(|t| t.kind == TokenKind::Op && t.value == "}");
        if the_line_has_a_token(&self.tokens, self.line) && !only_closing_braces {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: "#".into(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return Ok(());
        }
        let (start_line, start_column) = (self.line, self.column);
        let hash_at = self.index;
        self.index += 1;
        self.column += 1;
        let mut name = String::new();
        while self.index < self.chars.len()
            && the_character_is_of_a_name(self.chars[self.index], self.marks, false)
        {
            name.push(self.chars[self.index]);
            self.index += 1;
            self.column += 1;
        }
        if (name.is_empty() || name.starts_with(|character: char| character.is_ascii_digit()))
            && !self.the_directive_is_read_by_the_parser
        {
            return Err(SyntaxError::new(
                format!(
                    "This line does not contain a recognized action.\n     Specifically: {}",
                    the_line_of_the_hash(&self.chars, hash_at)
                ),
                start_line,
                start_column,
            ));
        }
        let mut argument = String::new();
        let argument_at = self.index;
        let mut previous: Option<char> = None;
        let escape_of_the_line = self
            .the_escape_chars
            .get((self.line as usize).saturating_sub(1))
            .copied()
            .unwrap_or('`');
        let comment_flag_of_the_line = self
            .the_comment_flags
            .get((self.line as usize).saturating_sub(1))
            .map(|flag| flag.as_str())
            .unwrap_or(";");
        while self.index < self.chars.len() && self.chars[self.index] != '\n' {
            let current = self.chars[self.index];
            if current == escape_of_the_line {
                argument.push(current);
                self.index += 1;
                self.column += 1;
                if self.index < self.chars.len() && self.chars[self.index] != '\n' {
                    argument.push(self.chars[self.index]);
                    previous = Some(self.chars[self.index]);
                    self.index += 1;
                    self.column += 1;
                }
                continue;
            }
            let comment_begins = matches!(previous, None | Some(' ') | Some('\t'))
                && comment_flag_of_the_line
                    .chars()
                    .enumerate()
                    .all(|(offset, letter)| {
                        self.index + offset < self.chars.len()
                            && self.chars[self.index + offset] == letter
                    });
            if comment_begins {
                while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                    self.index += 1;
                    self.column += 1;
                }
                break;
            }
            argument.push(current);
            previous = Some(current);
            self.index += 1;
            self.column += 1;
        }
        if name.eq_ignore_ascii_case("hotstring") {
            let argument = argument.trim();
            if argument.is_empty() {
                self.the_hotstrings_read_code = true;
            } else {
                let is_the_end_of_the_characters = argument
                    .get(..8)
                    .is_some_and(|head| head.eq_ignore_ascii_case("EndChars"))
                    && matches!(argument.as_bytes().get(8), Some(b' ') | Some(b'\t'));
                let is_no_mouse = argument.eq_ignore_ascii_case("NoMouse");
                if self
                    .dialect
                    .the_hotstring_directive_refuses_an_unknown_option()
                    && !is_the_end_of_the_characters
                    && !is_no_mouse
                    && let Err(offending) =
                        crate::hotkeys::the_options_of_a_hotstring_are_valid(argument)
                {
                    return Err(SyntaxError::new(
                        format!("Invalid option.\n     Specifically: {offending}"),
                        start_line,
                        start_column,
                    ));
                }
                for option in argument.split_whitespace() {
                    if option.eq_ignore_ascii_case("x") {
                        self.the_hotstrings_read_code = true;
                    } else if option.eq_ignore_ascii_case("x0") {
                        self.the_hotstrings_read_code = false;
                    }
                }
            }
        }
        if !self.dialect.carries_directive(&name) && !self.the_directive_is_read_by_the_parser {
            let text_of_the_line = format!("#{name}{argument}");
            return Err(SyntaxError::new(
                format!(
                    "This line does not contain a recognized action.\n     Specifically: {}",
                    the_text_of_the_logical_line_of_a_directive(
                        &self.chars,
                        &text_of_the_line,
                        self.index,
                        self.line,
                        self.dialect,
                        &self.the_escape_chars,
                    )
                ),
                start_line,
                start_column,
            ));
        }
        if name.eq_ignore_ascii_case("warn") {
            the_refusal_of_the_warn(
                self.dialect,
                &self.chars,
                hash_at,
                argument_at,
                &argument,
                start_line,
                start_column,
            )?;
        }
        self.tokens.push(Token {
            kind: TokenKind::Directive,
            value: name.to_lowercase(),
            line: start_line,
            column: start_column,
            spaced: before,
            quote: None,
        });
        let argument = argument.trim().to_string();
        if !argument.is_empty() {
            self.tokens.push(Token {
                kind: TokenKind::String,
                value: argument,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: None,
            });
        }
        Ok(())
    }

    fn lex_block_comment(&mut self) {
        let started_at_line_start = self.chars[self.the_start_of_the_current_line..self.index]
            .iter()
            .all(|c| matches!(c, ' ' | '\t' | '\r'));
        let start_line = self.line;
        self.index += 2;
        self.column += 2;
        while self.index < self.chars.len() {
            if self.chars[self.index] == '*' && self.chars.get(self.index + 1) == Some(&'/') {
                let closes = if started_at_line_start && self.line > start_line {
                    let cur_line_start = *self.the_starts_of_the_lines.last().unwrap_or(&0);
                    let at_line_start = self.chars[cur_line_start..self.index]
                        .iter()
                        .all(|c| matches!(c, ' ' | '\t' | '\r'));
                    if self.dialect.is_the_v1() {
                        at_line_start
                    } else {
                        let at_line_end = self.chars[self.index + 2..]
                            .iter()
                            .take_while(|&&c| c != '\n')
                            .all(|c| matches!(c, ' ' | '\t' | '\r'));
                        at_line_start || at_line_end
                    }
                } else {
                    true
                };
                if closes {
                    self.index += 2;
                    self.column += 2;
                    break;
                }
            }
            if self.chars[self.index] == '\n' {
                self.index += 1;
                self.line += 1;
                self.column = 1;
                self.the_starts_of_the_lines.push(self.index);
                self.the_start_of_the_current_line = self.index;
                self.the_start_of_the_current_line_tokens = self.tokens.len();
                self.open_delimiters_at_line_start = self.open_delimiters;
                continue;
            }
            self.index += 1;
            self.column += 1;
        }
        self.spaced = true;
    }

    fn try_lex_line_comment(&mut self, current: char, before: bool) -> bool {
        let the_comment_flag = self
            .the_comment_flags
            .get((self.line as usize).saturating_sub(1))
            .map(|flag| flag.as_str())
            .unwrap_or(";");
        let the_comment_begins = if the_comment_flag == ";" {
            current == ';'
        } else {
            the_comment_flag.chars().enumerate().all(|(offset, letter)| {
                self.index + offset < self.chars.len()
                    && self.chars[self.index + offset] == letter
            })
        };
        if the_comment_begins && (before || !the_line_has_a_token(&self.tokens, self.line)) {
            while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                self.index += 1;
            }
            return true;
        }
        false
    }

    fn lex_quoted_string_token(&mut self, current: char, before: bool) -> Result<(), SyntaxError> {
        let is_quote_remap = self.dialect.policy().parser.the_hotkeys_are_of_the_v2 && {
            let mut before_quote = self.index;
            while before_quote > self.the_start_of_the_current_line
                && matches!(self.chars[before_quote - 1], ' ' | '\t')
            {
                before_quote -= 1;
            }
            let after_colons = before_quote >= self.the_start_of_the_current_line + 3
                && self.chars[before_quote - 1] == ':'
                && self.chars[before_quote - 2] == ':'
                && {
                    let hk_name: String = self.chars
                        [self.the_start_of_the_current_line..before_quote - 2]
                        .iter()
                        .collect();
                    crate::hotkeys::parse(
                        hk_name.trim(),
                        self.dialect
                            .policy()
                            .runtime
                            .a_single_character_is_the_name_of_a_key,
                    )
                    .is_ok()
                };
            if after_colons {
                let mut after_quote = self.index + 1;
                let mut saw_ws = false;
                while after_quote < self.chars.len()
                    && matches!(self.chars[after_quote], ' ' | '\t' | '\r')
                {
                    if matches!(self.chars[after_quote], ' ' | '\t') {
                        saw_ws = true;
                    }
                    after_quote += 1;
                }
                after_quote >= self.chars.len()
                    || self.chars[after_quote] == '\n'
                    || (saw_ws && self.chars[after_quote] == ';')
            } else {
                false
            }
        };
        if is_quote_remap
            || (self.open_delimiters == 0
                && (self.dialect.policy().parser.the_hotkeys_are_of_the_v2
                    || self.dialect.policy().parser.the_hotkeys_are_labels)
                && {
                    let has_colon = match self.hotkey_colon_line {
                        Some((line_idx, has)) if line_idx == self.the_start_of_the_current_line => {
                            has
                        }
                        _ => {
                            let mut found = false;
                            let mut scan = self.the_start_of_the_current_line;
                            while scan + 1 < self.chars.len() && self.chars[scan] != '\n' {
                                if self.chars[scan] == ':' && self.chars[scan + 1] == ':' {
                                    found = true;
                                    break;
                                }
                                scan += 1;
                            }
                            self.hotkey_colon_line =
                                Some((self.the_start_of_the_current_line, found));
                            found
                        }
                    };
                    has_colon
                        && the_character_is_in_the_name_of_a_hotkey(
                            &self.chars,
                            self.the_start_of_the_current_line,
                            self.index,
                            self.dialect,
                        )
                })
        {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: current.to_string(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return Ok(());
        }
        let (start_line, start_column) = (self.line, self.column);
        let the_escape_char = self
            .the_escape_chars
            .get((self.line as usize).saturating_sub(1))
            .copied()
            .unwrap_or('`');
        let quote = current;
        let quote_index = self.index;
        self.index += 1;
        self.column += 1;
        let mut buffer = String::new();
        let mut the_text_of_the_section = String::new();
        let mut comment_at: Option<usize> = None;
        let mut the_line_was_merged_in_the_text = false;
        loop {
            let line_comment_flag = self
                .the_comment_flags
                .get((self.line as usize).saturating_sub(1))
                .map(|flag| flag.as_str())
                .unwrap_or(";");
            while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                if !self.the_newlines_join_the_line
                    && self.index > quote_index
                    && matches!(self.chars[self.index - 1], ' ' | '\t')
                    && (if line_comment_flag == ";" {
                        self.chars[self.index] == ';'
                    } else {
                        line_comment_flag
                            .chars()
                            .enumerate()
                            .all(|(offset, letter)| {
                                self.index + offset < self.chars.len()
                                    && self.chars[self.index + offset] == letter
                            })
                    })
                {
                    comment_at = Some(self.index);
                    while buffer.ends_with([' ', '\t']) {
                        buffer.pop();
                    }
                    while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                        self.index += 1;
                        self.column += 1;
                    }
                    break;
                }
                if self.chars[self.index] == quote {
                    if self.dialect.the_quote_escapes_the_quote()
                        && self.index + 1 < self.chars.len()
                    {
                        if self.chars[self.index + 1] == quote {
                            buffer.push(quote);
                            self.index += 2;
                            self.column += 2;
                            continue;
                        }
                        if self.chars[self.index + 1] == the_escape_char
                            && self.chars.get(self.index + 2) == Some(&quote)
                        {
                            buffer.push(quote);
                            self.index += 3;
                            self.column += 3;
                            continue;
                        }
                    }
                    break;
                }
                if self.chars[self.index] == the_escape_char && self.index + 1 < self.chars.len() {
                    let next = self.chars[self.index + 1];
                    if next == quote && !self.dialect.the_escape_protects_the_quote_of_a_text() {
                        self.index += 1;
                        self.column += 1;
                        continue;
                    }
                    buffer.push(self.dialect.the_escape_of_the_dialect(next));
                    self.index += 2;
                    self.column += 2;
                    continue;
                }
                buffer.push(self.chars[self.index]);
                self.index += 1;
                self.column += 1;
            }
            if self.index >= self.chars.len() || self.chars[self.index] != '\n' {
                break;
            }
            if self.the_newlines_join_the_line {
                buffer.push('\n');
                self.index += 1;
                self.line += 1;
                self.column += 1;
                continue;
            }
            let (section_match, _) = the_section_after_the_line(
                &self.chars,
                self.index + 1,
                self.line + 1,
                self.dialect,
                &self.the_escape_chars,
            )?;
            let Some((section, the_skipped_lines)) = section_match else {
                if self.dialect.is_the_v1()
                    && let Some((comma_idx, added_lines, comma_col, line_starts)) =
                        the_comma_continuation_after_the_line(&self.chars, self.index + 1)
                {
                    if buffer.ends_with('\r') {
                        buffer.pop();
                    }
                    comment_at = None;
                    self.index = comma_idx;
                    self.line += added_lines;
                    self.column = comma_col;
                    self.the_starts_of_the_lines.extend(line_starts);
                    continue;
                }
                if self.dialect.is_the_v1()
                    && let Some((op_idx, added_lines, op_col, line_starts)) =
                        the_operator_continuation_after_the_line(&self.chars, self.index + 1)
                {
                    if buffer.ends_with('\r') {
                        buffer.pop();
                    }
                    buffer.push(' ');
                    comment_at = None;
                    self.index = op_idx;
                    self.line += added_lines;
                    self.column = op_col;
                    self.the_starts_of_the_lines.extend(line_starts);
                    continue;
                }
                break;
            };
            if !section.closed {
                let start_of_the_line = quote_index - (start_column as usize - 1);
                let mut text: String = self.chars[start_of_the_line..self.index].iter().collect();
                if self.dialect.the_section_is_appended_without_a_space() {
                    let escape_of_the_section = self
                        .the_escape_chars
                        .get(((self.line + 1 + the_skipped_lines) as usize).saturating_sub(1))
                        .copied()
                        .unwrap_or('`');
                    text.push_str(&the_content_of_the_section_of_the_v1(
                        &section,
                        escape_of_the_section,
                    ));
                } else {
                    let rest: String = self.chars[section.after.min(self.chars.len())..]
                        .iter()
                        .collect();
                    text.push_str(rest.trim_end_matches(['\r', '\n']));
                }
                return Err(SyntaxError::new(
                    format!("Missing \")\"\n     Specifically: {text}"),
                    start_line,
                    start_column,
                ));
            }
            if the_text_of_the_section.is_empty() {
                buffer = the_text_without_the_comment(&buffer).to_string();
            }
            if self.dialect.the_section_is_appended_without_a_space() {
                let the_number = match &self.the_line_with_code {
                    Some((number, _)) if self.a_section_was_merged => *number,
                    _ => self.line,
                };
                let mut merged = match &self.the_line_with_code {
                    Some((_, code)) if self.a_section_was_merged => code.materialize(&self.chars),
                    _ => the_source_of_the_chars(
                        &self.chars,
                        self.the_start_of_the_current_line,
                        self.index,
                    ),
                };
                merged = the_text_without_the_comment(&merged).to_string();
                let escape_of_the_section = self
                    .the_escape_chars
                    .get(((self.line + 1 + the_skipped_lines) as usize).saturating_sub(1))
                    .copied()
                    .unwrap_or('`');
                merged.push_str(&the_content_of_the_section_of_the_v1(
                    &section,
                    escape_of_the_section,
                ));
                merged.push_str(&section.rest);
                let start_of_the_tokens =
                    self.the_start_of_the_current_line_tokens.min(self.tokens.len());
                self.tokens.truncate(start_of_the_tokens);
                self.open_delimiters = self.open_delimiters_at_line_start;
                let escape_of_the_line = self
                    .the_escape_chars
                    .get((the_number as usize).saturating_sub(1))
                    .copied()
                    .unwrap_or('`');
                let comment_flag_of_the_line = self
                    .the_comment_flags
                    .get((the_number as usize).saturating_sub(1))
                    .cloned()
                    .unwrap_or_else(|| ";".to_string());
                let merged_tokens = the_tokens_of_a_merged_line(
                    &merged,
                    self.dialect,
                    the_number,
                    escape_of_the_line,
                    &comment_flag_of_the_line,
                    false,
                )?;
                self.tokens.extend(merged_tokens);
                self.merged_lines.push((the_number, merged.clone()));
                self.the_line_with_code = Some((the_number, LineCode::Owned(merged)));
                self.the_token_start_of_the_line_with_code = start_of_the_tokens;
                self.the_start_of_the_current_line_tokens = start_of_the_tokens;
                self.open_delimiters_at_line_with_code = self.open_delimiters_at_line_start;
                self.a_section_was_merged = true;
                self.index = section.end;
                self.line += the_skipped_lines + section.lines.len() as u32 + 2;
                self.column = 1;
                the_line_was_merged_in_the_text = true;
                break;
            }
            let content = the_content_of_the_section(&section);
            the_text_of_the_section = content.clone();
            buffer.push_str(&the_escapes_of_a_text(
                &content,
                section.options.accent,
                self.dialect,
                '`',
            ));
            let start_of_the_line = quote_index - (start_column as usize - 1);
            let mut merged = the_source_of_the_chars(&self.chars, start_of_the_line, self.index);
            merged.push_str(&content);
            merged.push_str(&section.rest);
            self.merged_lines.push((start_line, merged));
            let section_start = self.index + 1;
            self.index = section.rest_at;
            let mut cursor = section_start;
            while cursor < section.end {
                self.the_starts_of_the_lines.push(cursor);
                match self.chars[cursor..section.end].iter().position(|c| *c == '\n') {
                    Some(at) => cursor += at + 1,
                    None => break,
                }
            }
            self.line += the_skipped_lines + section.lines.len() as u32 + 2;
            self.column = 1;
        }
        if the_line_was_merged_in_the_text {
            return Ok(());
        }
        if self.index >= self.chars.len() || self.chars[self.index] == '\n' {
            let start = quote_index - (start_column as usize - 1);
            let mut end = comment_at.unwrap_or(self.index);
            if comment_at.is_none() {
                while end < self.chars.len() && self.chars[end] != '\n' {
                    end += 1;
                }
            }
            let mut text = the_source_of_the_chars(&self.chars, start, end);
            if !the_text_of_the_section.is_empty() {
                let mut end_of_the_line = start;
                while end_of_the_line < self.chars.len() && self.chars[end_of_the_line] != '\n' {
                    end_of_the_line += 1;
                }
                text = the_source_of_the_chars(&self.chars, start, end_of_the_line);
                text.push_str(&the_text_of_the_section);
            }
            if self.dialect.the_text_that_is_not_closed_is_named_alone() {
                let mut end = comment_at.unwrap_or(self.index);
                if comment_at.is_none() {
                    while end < self.chars.len() && self.chars[end] != '\n' {
                        end += 1;
                    }
                }
                let text = the_source_of_the_chars(&self.chars, quote_index, end);
                if self.dialect.the_quote_that_is_not_closed_is_an_error() {
                    return Err(SyntaxError::new(
                        format!("Missing close-quote\n     Specifically: {text}"),
                        start_line,
                        start_column,
                    ));
                }
                self.tokens.push(Token {
                    kind: TokenKind::UnclosedText,
                    value: text,
                    line: start_line,
                    column: start_column,
                    spaced: before,
                    quote: Some(quote),
                });
                return Ok(());
            }
            self.tokens.push(Token {
                kind: TokenKind::UnclosedText,
                value: text,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: Some(quote),
            });
            return Ok(());
        }
        self.index += 1;
        self.column += 1;
        self.tokens.push(Token {
            kind: TokenKind::String,
            value: buffer,
            line: start_line,
            column: start_column,
            spaced: before,
            quote: Some(quote),
        });
        Ok(())
    }

    fn lex_number_token(&mut self, before: bool) -> Result<(), SyntaxError> {
        let (start_line, start_column) = (self.line, self.column);
        let start = self.index;
        let after_the_point_of_a_member = self
            .dialect
            .policy()
            .parser
            .the_item_after_the_member_point_is_a_whole_number
            && !before
            && self.tokens.last().is_some_and(|token| {
                token.kind == TokenKind::Op && token.value == "." && !token.spaced
            });
        self.index = if after_the_point_of_a_member {
            let mut end = self.index;
            while self.chars.get(end).is_some_and(char::is_ascii_digit) {
                end += 1;
            }
            end
        } else {
            the_end_of_the_number(
                &self.chars,
                self.index,
                self.dialect.the_exponent_needs_a_point(),
                self.marks,
            )
        };
        self.column += (self.index - start) as u32;
        let the_escape_of_the_line = self
            .the_escape_chars
            .get((self.line as usize).saturating_sub(1))
            .copied()
            .unwrap_or('`');
        let backslash = self.dialect.policy().lexer.the_backslash_is_a_letter_of_a_name
            && the_escape_of_the_line != '\\';
        if self.index < self.chars.len()
            && (the_character_is_a_letter(self.chars[self.index], self.marks, backslash)
                || (self.chars[self.index] == '`' && self.dialect.the_escape_may_be_in_a_name()))
        {
            let number_end = self.index;
            let mut name = self.chars[start..self.index].iter().collect::<String>();
            if self.chars[self.index] == the_escape_of_the_line {
                let escape = the_name_with_the_escape(
                    &self.chars,
                    self.index,
                    self.marks,
                    self.dialect,
                    the_escape_of_the_line,
                );
                if let Some(operator) = escape.operator {
                    self.column += (escape.end - number_end) as u32;
                    self.index = escape.end;
                    self.tokens.push(Token {
                        kind: TokenKind::Number,
                        value: self.chars[start..number_end].iter().collect(),
                        quote: None,
                        line: start_line,
                        column: start_column,
                        spaced: before,
                    });
                    self.tokens.push(Token {
                        kind: TokenKind::Op,
                        value: operator,
                        quote: None,
                        line: start_line,
                        column: start_column + (number_end - start) as u32,
                        spaced: false,
                    });
                    return Ok(());
                }
                name.push_str(&escape.name);
                self.index = escape.end;
            }
            while self.index < self.chars.len()
                && the_character_is_of_a_name(self.chars[self.index], self.marks, backslash)
            {
                name.push(self.chars[self.index]);
                self.index += 1;
            }
            if self.chars.get(self.index) == Some(&':')
                || self.dialect.the_number_may_be_followed_by_a_name()
            {
                self.column += (self.index - number_end) as u32;
            }
            self.tokens.push(Token {
                kind: TokenKind::Name,
                value: name,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: None,
            });
            return Ok(());
        }
        if self.dialect.the_name_may_not_carry_an_illegal_character()
            && self.chars.get(self.index) == Some(&'"')
        {
            let text: String = self.chars[start..self.index].iter().collect();
            if text.contains('.') {
                return Err(SyntaxError::new(
                    format!(
                        "This character is not allowed here.\n     Specifically: {}",
                        the_source_of_a_text(&self.chars, self.index)
                    ),
                    start_line,
                    start_column,
                ));
            }
            let end = the_end_of_a_symbol_that_carries_a_quote(&self.chars, self.index);
            let word: String = self.chars[start..end].iter().collect();
            self.column += (end - self.index) as u32;
            self.index = end;
            self.tokens.push(Token {
                kind: TokenKind::Name,
                value: word,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: None,
            });
            return Ok(());
        }
        self.tokens.push(Token {
            kind: TokenKind::Number,
            value: self.chars[start..self.index].iter().collect(),
            quote: None,
            line: start_line,
            column: start_column,
            spaced: before,
        });
        Ok(())
    }

    fn lex_identifier_or_escaped(&mut self, the_escape_of_the_line: char, before: bool) {
        let (start_line, start_column) = (self.line, self.column);
        let start = self.index;
        let name = the_name_with_the_escape(
            &self.chars,
            self.index,
            self.marks,
            self.dialect,
            the_escape_of_the_line,
        );
        self.index = name.end;
        self.column += (self.index - start) as u32;
        if name.operator.is_none()
            && self.dialect.the_name_may_not_carry_an_illegal_character()
            && self.chars.get(self.index) == Some(&'"')
        {
            let end = the_end_of_a_symbol_that_carries_a_quote(&self.chars, self.index);
            let word = the_symbol_that_carries_a_quote(
                &self.chars,
                self.index,
                end,
                &name,
                the_escape_of_the_line,
                self.dialect,
            );
            self.column += (end - self.index) as u32;
            self.index = end;
            self.tokens.push(Token {
                kind: TokenKind::Name,
                value: word,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: None,
            });
            return;
        }
        let word = name.name;
        let word_is_empty = word.is_empty();
        if !word_is_empty {
            let kind = if is_keyword_word(&word, self.dialect) {
                TokenKind::Keyword
            } else {
                TokenKind::Name
            };
            self.tokens.push(Token {
                kind,
                value: word,
                line: start_line,
                column: start_column,
                spaced: before,
                quote: None,
            });
        }
        if let Some(operator) = name.operator {
            if word_is_empty
                && !before
                && matches!(operator.as_str(), "/" | "=")
                && self.tokens.last().is_some_and(|t| {
                    t.line == start_line && t.kind == TokenKind::Op && t.value == "/"
                })
            {
                if let Some(last) = self.tokens.last_mut() {
                    last.value = if operator == "/" {
                        "//".into()
                    } else {
                        "/=".into()
                    };
                }
            } else {
                self.tokens.push(Token {
                    kind: TokenKind::Op,
                    value: operator,
                    quote: None,
                    line: start_line,
                    column: start_column + (name.operator_at - start) as u32,
                    spaced: false,
                });
            }
        }
    }

    fn lex_v2_hotstring(&mut self, before: bool) {
        let start_column = self.column;
        let start = self.index;
        while self.index < self.chars.len() && self.chars[self.index] != '\n' {
            self.index += 1;
            self.column += 1;
        }
        let text: String = self.chars[start..self.index].iter().collect();
        let mut after = self.index;
        if after < self.chars.len() && self.chars[after] == '\r' {
            after += 1;
        }
        let mut the_text = text;
        if after < self.chars.len() && self.chars[after] == '\n' {
            let mut at = after + 1;
            while at < self.chars.len() && (self.chars[at] == ' ' || self.chars[at] == '\t') {
                at += 1;
            }
            if at < self.chars.len()
                && self.chars[at] == '('
                && the_rest_of_the_line_is_blank(&self.chars, at + 1)
            {
                let content_start = at + 1;
                let mut line_begin = content_start;
                let mut closing: Option<usize> = None;
                while line_begin <= self.chars.len() {
                    let mut line_end = line_begin;
                    while line_end < self.chars.len() && self.chars[line_end] != '\n' {
                        line_end += 1;
                    }
                    let line_text: String = self.chars[line_begin..line_end].iter().collect();
                    if line_begin != content_start && line_text.trim() == ")" {
                        closing = Some(line_begin);
                        break;
                    }
                    if line_end >= self.chars.len() {
                        break;
                    }
                    line_begin = line_end + 1;
                }
                if let Some(close_start) = closing {
                    let content: String =
                        self.chars[content_start..close_start].iter().collect();
                    the_text.push('\n');
                    the_text.push_str(content.trim_end_matches(['\r', '\n']));
                    let consumed = self.chars[self.index..close_start]
                        .iter()
                        .filter(|character| **character == '\n')
                        .count() as u32;
                    self.line += consumed;
                    self.index = close_start;
                    while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                        self.index += 1;
                    }
                    self.column = 1;
                }
            }
        }
        if self.the_hotstrings_read_code
            && the_hotstring_of_the_v2_has_a_block(&the_text)
            && the_block_of_the_hotstring_follows(&self.chars, &the_text, self.index)
        {
            let mut end = self.index;
            let mut depth = if strip_hotstring_trailing_comment(&the_text)
                .trim_end()
                .ends_with('{')
            {
                1i32
            } else {
                0i32
            };
            let mut at = end;
            while at < self.chars.len() {
                let mut line_end = at;
                while line_end < self.chars.len() && self.chars[line_end] != '\n' {
                    line_end += 1;
                }
                let mut saw_closing_brace = false;
                let mut quote: Option<char> = None;
                let mut escaped = false;
                let mut prev_ws_or_start = true;
                for &character in &self.chars[at..line_end] {
                    if let Some(q) = quote {
                        if escaped {
                            escaped = false;
                        } else if character == '`' {
                            escaped = true;
                        } else if character == q {
                            quote = None;
                        }
                        prev_ws_or_start = false;
                        continue;
                    }
                    if character == ';' && prev_ws_or_start {
                        break;
                    }
                    match character {
                        '"' | '\'' => quote = Some(character),
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            saw_closing_brace = true;
                        }
                        _ => {}
                    }
                    prev_ws_or_start = matches!(character, ' ' | '\t');
                }
                if depth <= 0 && saw_closing_brace {
                    end = line_end;
                    break;
                }
                if line_end >= self.chars.len() {
                    end = line_end;
                    break;
                }
                at = line_end + 1;
            }
            let block: String = self.chars[self.index..end].iter().collect();
            the_text.push_str(block.trim_end_matches(['\r', '\n']));
            let consumed = self.chars[self.index..end]
                .iter()
                .filter(|character| **character == '\n')
                .count() as u32;
            self.line += consumed;
            self.index = end;
            while self.index < self.chars.len() && self.chars[self.index] != '\n' {
                self.index += 1;
            }
            self.column = 1;
        }
        self.tokens.push(Token {
            kind: TokenKind::String,
            value: the_text.trim_end_matches('\r').to_string(),
            line: self.line,
            column: start_column,
            spaced: before,
            quote: None,
        });
    }

    fn lex_operator_or_symbol(
        &mut self,
        current: char,
        the_escape_of_the_line: char,
        before: bool,
    ) {
        let last_is_number = self
            .tokens
            .last()
            .is_some_and(|token| token.kind == TokenKind::Number);
        if let Some(operator) =
            match_operator_at(&self.chars, self.index, before, self.dialect, last_is_number)
        {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: operator.to_string(),
                quote: None,
                line: self.line,
                column: self.column,
                spaced: before,
            });
            match operator {
                "(" | "[" => self.open_delimiters += 1,
                ")" | "]" => self.open_delimiters = self.open_delimiters.saturating_sub(1),
                _ => {}
            }
            let len = operator.len();
            self.index += len;
            self.column += len as u32;
            return;
        }
        if current == '$' && self.tokens.len() == self.the_start_of_the_current_line_tokens {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: "$".into(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return;
        }
        if current == '`' && self.dialect.is_the_v1() && the_escape_of_the_line != '`' {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: "`".into(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return;
        }
        if current == '`'
            && self.dialect.policy().parser.the_hotkeys_are_of_the_v2
            && the_character_is_in_the_name_of_a_hotkey(
                &self.chars,
                self.the_start_of_the_current_line,
                self.index,
                self.dialect,
            )
        {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: "`".into(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return;
        }
        if matches!(current, '@' | '\\')
            && self.dialect.policy().parser.the_hotkeys_are_of_the_v2
            && the_character_is_in_the_name_of_a_hotkey(
                &self.chars,
                self.the_start_of_the_current_line,
                self.index,
                self.dialect,
            )
        {
            self.tokens.push(Token {
                kind: TokenKind::Op,
                value: current.to_string(),
                line: self.line,
                column: self.column,
                spaced: before,
                quote: None,
            });
            self.index += 1;
            self.column += 1;
            return;
        }
        self.tokens.push(Token {
            kind: TokenKind::Op,
            value: current.to_string(),
            line: self.line,
            column: self.column,
            spaced: before,
            quote: None,
        });
        self.index += 1;
        self.column += 1;
    }
}

fn tokenize_the_source(
    source: &str,
    dialect: &'static dyn crate::dialect::Dialect,
    the_newlines_join_the_line: bool,
    the_escape_char_of_the_text: Option<char>,
    the_comment_flag_of_the_text: Option<&str>,
    the_directive_is_read_by_the_parser: bool,
) -> Result<(Vec<Token>, MergedLines), SyntaxError> {
    SourceTokenizer::new(
        source,
        dialect,
        the_newlines_join_the_line,
        the_escape_char_of_the_text,
        the_comment_flag_of_the_text,
        the_directive_is_read_by_the_parser,
    )
    .run()
}

/// Whether the point at the place begins a number.
///
/// The numbers of v2 may begin with a point, and the point of a member
/// comes after a value: `x.5` is the member of `x` that is named `5`, and
/// it is not the number 0.5.
///
/// Measured on the binary of v2.0.19.
fn the_point_begins_a_number(
    chars: &[char],
    index: usize,
    tokens: &[Token],
    before: bool,
) -> bool {
    // A point that is not followed by a digit is the point of the member.
    if !chars
        .get(index + 1)
        .is_some_and(|next| next.is_ascii_digit())
    {
        return false;
    }
    if before {
        return true;
    }
    // The point of a member comes after a value.
    match tokens.last() {
        Some(token) => !the_token_ends_a_value(token),
        None => true,
    }
}

/// Whether the token is one that a value may follow.
///
/// A name, a number and a text are values, and so is the group that
/// closes with a bracket.
fn the_token_ends_a_value(token: &Token) -> bool {
    match token.kind {
        TokenKind::Name | TokenKind::Number | TokenKind::String => true,
        TokenKind::Op => matches!(token.value.as_str(), ")" | "]" | "}"),
        _ => false,
    }
}

/// Where a number ends.
///
/// The numbers of v2 are the decimals, the hex -- `0x` and the digits of
/// the base of sixteen -- and the decimals with an exponent, like `1e3`.
/// There is no binary and no octal: `0b1010` is a name that begins with
/// a number, and v2 refuses the script that carries it.
///
/// A number has one point, and the point is in the middle of it: the
/// point of `1.5.2` is the member operator of the float.
///
/// Measured on the binary of v2.0.19.
/// Whether the digits of an exponent follow, after the sign that it may carry.
fn the_digits_of_an_exponent_follow(chars: &[char], from: usize) -> bool {
    let mut at = from;
    if matches!(chars.get(at), Some(&'+') | Some(&'-')) {
        at += 1;
    }
    chars.get(at).is_some_and(|digit| digit.is_ascii_digit())
}
fn the_end_of_the_number(
    chars: &[char],
    start: usize,
    the_exponent_needs_a_point: bool,
    marks: bool,
) -> usize {
    // The hex of v2.
    if chars.get(start) == Some(&'0')
        && matches!(chars.get(start + 1), Some(&'x') | Some(&'X'))
        && chars
            .get(start + 2)
            .is_some_and(|digit| digit.is_ascii_hexdigit())
    {
        let mut index = start + 2;
        while index < chars.len() && chars[index].is_ascii_hexdigit() {
            index += 1;
        }
        return index;
    }
    let mut index = start;
    while index < chars.len() && chars[index].is_ascii_digit() {
        index += 1;
    }
    let mut the_number_has_a_point = false;
    if chars.get(index) == Some(&'.') {
        // Measured on the binary of v2.0.19: the point is in
        // the number when a name does not come after it: `1.ToString` is the
        // number 1 and the member that follows it, and `1.` is the number
        // 1.0.
        // The point of the concat-assign is not the point of the number:
        // `n.1.="D"` is the property "1" of `n` written by `.=`, and the
        // binary reads the number 1 and the operator. Measured on the binary
        // of v2.0.19.
        // The point of a number that carries an exponent is the point of the
        // number even when a letter follows it: `1.e3` is 1000.0 and `1.e-3`
        // is 0.001. Measured on the binary of v2.0.19.
        let the_point_is_in_the_number = match chars.get(index + 1) {
            Some('=') => false,
            Some(letter)
                if (*letter == 'e' || *letter == 'E')
                    && the_digits_of_an_exponent_follow(chars, index + 2) =>
            {
                true
            }
            Some(character) if the_character_is_a_letter(*character, marks, false) => false,
            _ => true,
        };
        if the_point_is_in_the_number {
            the_number_has_a_point = true;
            index += 1;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
        }
    }
    // The exponent of v2: the `e`, the sign and the digits. An `e` that
    // has no digits after it is not an exponent, and the name that
    // begins with the number is refused by the caller.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // scientific notation of the v1 needs a decimal point: the "1.0e4" is
    // the number 10000, and the "1e2" is a name. The v2 reads the "1e2" as
    // the number 100.
    if (!the_exponent_needs_a_point || the_number_has_a_point)
        && matches!(chars.get(index), Some(&'e') | Some(&'E'))
    {
        let mut after = index + 1;
        if matches!(chars.get(after), Some(&'+') | Some(&'-')) {
            after += 1;
        }
        if chars.get(after).is_some_and(|digit| digit.is_ascii_digit()) {
            while after < chars.len() && chars[after].is_ascii_digit() {
                after += 1;
            }
            return after;
        }
    }
    index
}

#[cfg(test)]
mod tests {
    /// The null assignment of the v2.1 is one token, and the v2.0.19 does not
    /// know it.
    ///
    /// Measured on the binary of v2.0.19: `x ??= 5` is refused at
    /// the load; the v2.1 has the operator of its own.
    #[test]
    fn the_null_assignment_is_a_token_of_the_v2_1() {
        let tokens = tokenize_with("z ??= 5", crate::dialect::v2_1()).expect("tokens");
        assert!(
            tokens
                .iter()
                .any(|token| token.kind == TokenKind::Op && token.value == "??="),
            "{tokens:?}"
        );
        let tokens = tokenize_with("z ??= 5", crate::dialect::v2()).expect("tokens");
        assert!(
            !tokens
                .iter()
                .any(|token| token.kind == TokenKind::Op && token.value == "??="),
            "{tokens:?}"
        );
    }
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        tokenize(source)
            .expect("parses")
            .iter()
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn a_string_is_one_token() {
        let tokens = tokenize("Send \"hello world\"").expect("parses");
        assert_eq!(tokens[0].value, "Send");
        assert_eq!(tokens[1].kind, TokenKind::String);
        assert_eq!(tokens[1].value, "hello world");
    }

    #[test]
    fn a_comment_is_not_a_token() {
        assert_eq!(
            kinds("Send \"a\" ; this is a comment"),
            // A command is a name, not a word of the grammar.
            vec![TokenKind::Name, TokenKind::String, TokenKind::Eof]
        );
    }

    #[test]
    fn an_unterminated_string_is_an_error() {
        // Measured on the binary of v2.0.19: the quote that is
        // not closed is named, and the line of the script says where it was.
        //
        // Measured on the binary of the v2.0.33 on 2026-11-26: the text
        // that is not closed is refused when the lines of the script are
        // read, and it is a refusal of the load -- the lexer keeps the
        // text and the parser refuses it.
        let tokens = tokenize("Send \"never closed").expect("the text is kept");
        assert_eq!(tokens[1].kind, TokenKind::UnclosedText);
        assert_eq!(tokens[1].line, 1);
        let tokens = tokenize("Send 'never closed").expect("the text is kept");
        assert_eq!(tokens[1].kind, TokenKind::UnclosedText);
        assert_eq!(tokens[1].line, 1);
    }

    #[test]
    fn the_text_that_is_not_closed_is_refused_by_the_parser() {
        // Measured on the binary of the v2.0.33: the quote that is not
        // closed is named, and the line of the script says where it was.
        let error = crate::parser::parse("Send \"never closed").expect_err("fails");
        assert_eq!(error.line, 1);
        assert_eq!(
            error.message,
            "Missing \"\"\"\n     Specifically: Send \"never closed"
        );
        let error = crate::parser::parse("Send 'never closed").expect_err("fails");
        assert_eq!(error.line, 1);
        assert_eq!(
            error.message,
            "Missing \"'\"\n     Specifically: Send 'never closed"
        );
    }

    #[test]
    fn a_text_is_between_double_quotes_or_between_single_quotes() {
        // Measured on the binary of v2.0.19.
        let tokens = tokenize("x := 'hello'").expect("parses");
        assert_eq!(tokens[2].kind, TokenKind::String);
        assert_eq!(tokens[2].value, "hello");
        // The token keeps the quote that was written: the source of the
        // script is rebuilt from the tokens.
        assert_eq!(tokens[2].quote, Some('\''));
        let tokens = tokenize("x := \"hello\"").expect("parses");
        assert_eq!(tokens[2].quote, Some('"'));
    }

    #[test]
    fn the_escape_of_the_dialect_is_the_backtick_in_the_two_kinds_of_text() {
        // Measured on the binary of v2.0.19.
        let tokens = tokenize("x := 'a`nb'").expect("parses");
        assert_eq!(tokens[2].value, "a\nb");
        let tokens = tokenize("x := \"a`nb\"").expect("parses");
        assert_eq!(tokens[2].value, "a\nb");
    }

    #[test]
    fn a_text_does_not_cross_a_line() {
        // Measured on the binary of v2.0.19.
        //
        // Measured on the binary of the v2.0.33 on 2026-11-26: the text
        // that crosses a line is refused when the lines of the script are
        // read, and the lexer keeps it.
        let tokens = tokenize("x := \"a\nb\"").expect("the text is kept");
        assert_eq!(tokens[2].kind, TokenKind::UnclosedText);
        assert_eq!(tokens[2].line, 1);
    }

    #[test]
    fn a_number_keeps_its_point() {
        let tokens = tokenize("x := 3.5").expect("parses");
        assert_eq!(tokens[2].kind, TokenKind::Number);
        assert_eq!(tokens[2].value, "3.5");
    }

    #[test]
    fn the_hex_of_v2_is_one_token() {
        let tokens = tokenize("x := 0xE9").expect("parses");
        assert_eq!(tokens[2].kind, TokenKind::Number);
        assert_eq!(tokens[2].value, "0xE9");
    }

    #[test]
    fn the_exponent_of_v2_is_one_token() {
        let tokens = tokenize("x := 1e3").expect("parses");
        assert_eq!(tokens[2].kind, TokenKind::Number);
        assert_eq!(tokens[2].value, "1e3");
    }

    #[test]
    fn a_number_has_one_point() {
        let tokens = tokenize("x := 1.5.2").expect("parses");
        assert_eq!(tokens[2].value, "1.5");
        assert_eq!(tokens[3].value, ".");
    }

    #[test]
    fn a_name_that_begins_with_a_number_is_kept_by_the_lexer() {
        // Measured on the binary of v2.0.19: the script
        // does not load at all.
        //
        // Measured on the binary of the v2.0.33 on 2026-11-26: the refusal
        // of the name is the refusal of an expression: the lexer keeps the
        // name and the parser refuses it, and the refusal of the load that
        // comes before it is the one that is reported.
        let tokens = tokenize("x := 12abc").expect("the name is kept");
        assert_eq!(tokens[2].kind, TokenKind::Name);
        assert_eq!(tokens[2].value, "12abc");
        assert_eq!(tokens[2].line, 1);
    }

    #[test]
    fn the_longest_operator_wins() {
        let tokens = tokenize("x := a >>>= b").expect("parses");
        assert_eq!(tokens[3].value, ">>>=");
    }

    #[test]
    fn the_assignment_operators_of_v2_are_one_token() {
        // The table of v2 has `|=`, `^=`, `&=` and `~=`, and the lexer
        // has to carry them: the longest match wins.
        for operator in ["|=", "^=", "&=", "~="] {
            let tokens = tokenize(&format!("x {operator} 2")).expect("parses");
            assert_eq!(tokens[1].value, operator);
        }
    }

    #[test]
    fn a_decrement_after_a_number_is_a_subtraction() {
        let tokens = tokenize("x := 5--3").expect("parses");
        assert_eq!(tokens[3].value, "-");
    }

    #[test]
    fn a_decrement_after_a_name_is_a_decrement() {
        let tokens = tokenize("x--").expect("parses");
        assert_eq!(tokens[1].value, "--");
    }

    #[test]
    fn a_directive_is_a_directive() {
        let tokens = tokenize("#Requires AutoHotkey v2.0.19\n").expect("parses");
        assert_eq!(tokens[0].kind, TokenKind::Directive);
        assert_eq!(tokens[0].value, "requires");
        assert_eq!(tokens[1].kind, TokenKind::String);
        assert_eq!(tokens[1].value, "AutoHotkey v2.0.19");
    }

    #[test]
    fn a_name_carries_any_character_that_is_not_ascii() {
        // Measured on the binary of v2.0.33: the name of the v2 carries any
        // character that is not ASCII, and the `★` of a name is a name:
        // `★a★b★c()` is a function that the official loads. The upstream
        // says the same in its `IS_IDENTIFIER_CHAR`: a character above the
        // ASCII is one.
        let tokens = tokenize("★a★b★c").expect("parses");
        assert_eq!(tokens[0].kind, TokenKind::Name);
        assert_eq!(tokens[0].value, "★a★b★c");
        let tokens = tokenize("a€b").expect("parses");
        assert_eq!(tokens[0].value, "a€b");
    }

    #[test]
    fn the_word_for_is_a_keyword() {
        // v2 reserves the word: a script cannot use it as a name.
        let tokens = tokenize("for x in y").expect("parses");
        assert_eq!(tokens[0].kind, TokenKind::Keyword);
        assert_eq!(tokens[0].value, "for");
        assert_eq!(tokens[2].kind, TokenKind::Keyword);
        assert_eq!(tokens[2].value, "in");
    }

    #[test]
    fn the_word_operators_are_keywords() {
        let tokens = tokenize("a is b and c").expect("parses");
        assert_eq!(tokens[1].kind, TokenKind::Keyword);
        assert_eq!(tokens[1].value, "is");
        assert_eq!(tokens[3].kind, TokenKind::Keyword);
        assert_eq!(tokens[3].value, "and");
    }

    #[test]
    fn the_script_may_begin_with_the_byte_order_mark() {
        // Measured on the binary of v2.0.19: the script may
        // begin with the byte order mark, and the mark is not a character of
        // it.
        let tokens = tokenize("\u{feff}x := 1\n").expect("parses");
        assert_eq!(tokens[0].kind, TokenKind::Name);
        assert_eq!(tokens[0].value, "x");
    }

    #[test]
    fn the_byte_order_mark_is_a_letter_of_a_name() {
        // Measured on the binary of v2.0.19: the mark is a
        // letter of a name, and the name may begin with it.
        let tokens = tokenize("x\u{feff}y := 1\n").expect("parses");
        assert_eq!(tokens[0].kind, TokenKind::Name);
        assert_eq!(tokens[0].value, "x\u{feff}y");
    }

    #[test]
    fn the_name_that_begins_with_a_number_and_a_mark_is_kept_by_the_lexer() {
        // Measured on the binary of v2.0.19: the name that
        // begins with a number is refused, and the character that cannot be
        // written is a question mark.
        //
        // Measured on the binary of the v2.0.33 on 2026-11-26: the lexer
        // keeps the name and the parser refuses it.
        let tokens = tokenize("1\u{feff}x := 1\n").expect("the name is kept");
        assert_eq!(tokens[0].kind, TokenKind::Name);
        assert_eq!(tokens[0].value, "1\u{feff}x");
    }

    #[test]
    fn the_directive_without_a_name_is_a_line_that_holds_no_action() {
        // Measured on the binary of v2.0.19: a hash that has
        // no name is not a directive, and the line holds no action.
        let error = tokenize("#\n").expect_err("does not lex");
        assert_eq!(
            error.message,
            "This line does not contain a recognized action.\n     Specifically: #"
        );
    }

    #[test]
    fn the_directive_with_a_number_is_a_line_that_holds_no_action() {
        // Measured on the binary of v2.0.19: the name of a
        // directive may not begin with a number.
        let error = tokenize("#123\n").expect_err("does not lex");
        assert_eq!(
            error.message,
            "This line does not contain a recognized action.\n     Specifically: #123"
        );
    }

    #[test]
    fn the_directive_that_is_not_known_is_a_line_that_holds_no_action() {
        // Measured on the binary of v2.0.19: the names that
        // the v2 knows are nineteen, and a name that is not one of them is
        // not a directive at all.
        let error = tokenize("#Foo Bar\n").expect_err("does not lex");
        assert_eq!(
            error.message,
            "This line does not contain a recognized action.\n     Specifically: #Foo Bar"
        );
    }

    #[test]
    fn the_semicolon_is_a_comment_only_when_it_is_apart() {
        // Measured on the binary of v2.0.19: the semicolon is
        // the beginning of a comment when it is at the start of a line or
        // when a space comes before it. The one that is glued to the token
        // that comes before it is a character of the script.
        let tokens = tokenize("x := 1;c").expect("parses");
        assert_eq!(tokens[3].kind, TokenKind::Op);
        assert_eq!(tokens[3].value, ";");
        // The semicolon that has a space before it is a comment.
        let tokens = tokenize("x := 1 ;c").expect("parses");
        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[3].kind, TokenKind::Eof);
        // The semicolon that opens a line is a comment.
        let tokens = tokenize(";c").expect("parses");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].kind, TokenKind::Eof);
    }

    #[test]
    fn the_point_of_a_number_is_not_the_point_of_a_member() {
        // Measured on the binary of v2.0.19: the point is in
        // the number when a name does not come after it: `1.ToString` is the
        // number 1 and the member that follows it, and `1.` is the number
        // 1.0.
        let tokens = tokenize("x := 1.ToString").expect("parses");
        assert_eq!(tokens[2].kind, TokenKind::Number);
        assert_eq!(tokens[2].value, "1");
        assert_eq!(tokens[3].value, ".");
        assert_eq!(tokens[4].value, "ToString");
        // The point with no name after it is in the number.
        let tokens = tokenize("x := 1.").expect("parses");
        assert_eq!(tokens[2].value, "1.");
    }

    #[test]
    fn the_three_way_comparison_is_not_a_token() {
        // Measured on the binary of v2.0.19: the table of the
        // v2 has `===`, and its lexer does not match it: the three signs are
        // the `==` and the `=`.
        let tokens = tokenize("x := 1 === 1").expect("parses");
        assert_eq!(tokens[3].value, "==");
        assert_eq!(tokens[4].value, "=");
    }

    // -- the continuation sections ----------------------------------------
    //
    // Measured on the binary of v2.0.19, with the probes under
    // `egm-review/keysharp-audit/wp2/`.

    /// The values of the tokens of a script, without the newlines and the
    /// end of the source.
    fn values(source: &str) -> Vec<String> {
        tokenize(source)
            .expect("parses")
            .into_iter()
            .filter(|token| token.kind != TokenKind::Newline && token.kind != TokenKind::Eof)
            .map(|token| token.value)
            .collect()
    }

    /// The value of the first text of a script.
    fn text(source: &str) -> String {
        tokenize(source)
            .expect("parses")
            .into_iter()
            .find(|token| token.kind == TokenKind::String)
            .map(|token| token.value)
            .expect("a text")
    }

    #[test]
    fn a_section_outside_a_text_is_the_source_text_of_the_line() {
        // p12: the content of the section is spliced into the expression,
        // and the names are the concatenation of it.
        assert_eq!(values("Var :=\n(\na\nb\n)"), ["Var", ":=", "a", "b"]);
        // p14: the line above is a statement of its own, and the section
        // continues the expression of it.
        assert_eq!(values("n :=\n(\n1\n+ 2\n)"), ["n", ":=", "1", "+", "2"]);
        // p13: the merge is textual, and the operator is split across the
        // boundary.
        assert_eq!(values("op :\n(Join\n= 5\n)"), ["op", ":=", "5"]);
    }

    #[test]
    fn a_section_that_follows_a_text_is_a_part_of_that_text() {
        // p03: the newlines of the section are the text, and the text of the
        // string goes on to the line that closes it.
        let source = "Var := \"\n(\nA line.\nBy default.\n)\"";
        assert_eq!(values(source).len(), 3);
        assert_eq!(text(source), "A line.\nBy default.");
        // p10: the text that is opened on one content line and closed on a
        // later one is one text.
        let source = "Var :=\n(\n\"A line.\nA line of text.\"\n)";
        assert_eq!(text(source), "A line.\nA line of text.");
    }

    #[test]
    fn the_comment_of_the_line_above_a_section_is_of_no_account() {
        // p01: the line above ends with a text and a comment, and the text
        // of the line is the one before the comment. r01: the quote after
        // the comment is a part of the comment.
        assert_eq!(
            text("Var := \"This is a string, ; Comment.\"\n(\n    followed by a comment.\n)\""),
            "This is a string,followed by a comment."
        );
        // p02: the same when the text of the line above is not closed.
        assert_eq!(
            text("Var := \"This is a string, ; Comment.\n(\n    followed by a comment.\n)\""),
            "This is a string,followed by a comment."
        );
        // q01: the comment of the line above is stripped even when the text
        // of the line is closed, and the space that keeps two names apart
        // is not added inside a text.
        assert_eq!(text("Var := \"a ; b\"\n(\nc\n)\""), "ac");
        // q03: the comment of a line of source text is stripped, and the
        // section is spliced into the code.
        assert_eq!(
            values("x := 1 ; comment\n(Join\n+ 2\n)"),
            ["x", ":=", "1", "+", "2"]
        );
    }

    #[test]
    fn the_blank_lines_and_the_comments_before_a_section_are_of_no_account() {
        // p15: the blank lines and the comment lines between the line that
        // has code and the section are not a part of the merge.
        let source = "gap := \"   ; Comment.\n; Comment.\n\n( LTrim Join    ; Comment.\n   ; This is not a comment; it is literal.\n)\"";
        assert_eq!(text(source), "; This is not a comment; it is literal.");
        // p04: the section after a block comment joins the line above it.
        assert_eq!(
            values("Var :=\n(\n obj\n)\n/* Comment is ignored */\n(\n  .prop\n)"),
            ["Var", ":=", "obj", ".", "prop"]
        );
    }

    #[test]
    fn a_block_comment_is_not_a_token() {
        // Measured on the binary of v2.0.19: the block comment
        // is of no account, and the code around it is one line.
        assert_eq!(
            values("x := 1 /* a comment */ + 2"),
            ["x", ":=", "1", "+", "2"]
        );
        // The newlines of a block comment are lines of the script too.
        let tokens = tokenize("x := 1 /* a\ncomment */ + 2").expect("parses");
        assert_eq!(tokens.last().map(|token| token.line), Some(2));
    }

    #[test]
    fn the_options_of_a_section_are_read() {
        // p08: LTrim takes the leading whitespace of every line away.
        assert_eq!(
            text("Var := \"\n( LTrim\n    One.\n    Two.\n)\""),
            "One.\nTwo."
        );
        // p08: LTrim0 keeps the leading whitespace of every line.
        assert_eq!(
            text("Var := \"\n( LTrim0\n    One.\n  Two.\n)\""),
            "    One.\n  Two."
        );
        // p08: RTrim0 keeps the trailing whitespace of every line.
        assert_eq!(
            text("Var := \"\n( RTrim0\none   \ntwo   \n)\""),
            "one   \ntwo   "
        );
        // p08: the indentation of the first content line is what is taken
        // away by default.
        assert_eq!(
            text("Var := \"\n(\n    One.\n    Two.\n  Three.\n)\""),
            "One.\nTwo.\n  Three."
        );
        // q05: a blank line is a line of the section.
        assert_eq!(text("Var := \"\n(\none\n\ntwo\n)\""), "one\n\ntwo");
    }

    #[test]
    fn the_option_comments_takes_the_comments_of_the_lines_away() {
        // q07 and p10: a line that carries only a comment is not a line of
        // the section at all -- it contributes nothing, not even a newline --
        // and the comment of a line takes the whitespace to its left away.
        assert_eq!(
            text("Var := \"\n(c\none   ; trailing comment\n; only a comment\ntwo\n)\""),
            "one\ntwo"
        );
        // q09: `C` is a spelling of the option.
        assert_eq!(text("Var := \"\n(C\none ; c\ntwo\n)\""), "one\ntwo");
        // p10: with RTrim0 the whitespace to the left of the comment is
        // still taken away, and the whitespace at the end of a line that
        // has no comment is kept.
        assert_eq!(
            text("Var := \"\n(Comments RTrim0\none   ; cmt\ntwo   \n)\""),
            "one\ntwo   "
        );
    }

    #[test]
    fn the_string_of_the_option_join_is_the_delimiter() {
        // p07: the string of the option joins the lines, and the option is
        // read in any case.
        assert_eq!(text("Var := \"\n( Join|\none\ntwo\n)\""), "one|two");
        assert_eq!(text("Var := \"\n(Join##\none\ntwo\n)\""), "one##two");
        assert_eq!(text("Var := \"\n(Join%\none\ntwo\n)\""), "one%two");
        // p07: the string is at most fifteen characters long.
        assert_eq!(
            text("Var := \"\n(Join0123456789abcdefGHI\none\ntwo\n)\""),
            "one0123456789abcdetwo"
        );
        // p09: the string of the option is source text as well: it is a
        // part of a name when the section is spliced into an expression.
        assert_eq!(
            values("name :=\n(JoinrL\nSt\nen(\"abcde\")\n)"),
            ["name", ":=", "StrLen", "(", "abcde", ")"]
        );
    }

    #[test]
    fn the_accent_of_a_section_makes_the_backtick_a_literal() {
        // p11: the accent option turns the escapes off.
        assert_eq!(text("Var := \"\n(`\nesc`ttab\n)\""), "esc`ttab");
        // The same text without the option translates the escapes.
        assert_eq!(text("Var := \"\n(\nesc`ttab\n)\""), "esc\ttab");
        // p09: the escaped closing parenthesis is a part of the text.
        assert_eq!(
            text("Var := \"\n(\n`)Escaped closing paren.\n)\""),
            ")Escaped closing paren."
        );
    }

    #[test]
    fn a_section_may_follow_a_section_on_the_same_logical_line() {
        // p12: the second section joins the line that the first one made,
        // and the name that ends that line is kept apart from the content of
        // the second one by a space.
        let tokens =
            tokenize("arr := Array(\n(Join,\na\nb\n)\n(Join,\nc\nd\n)\n)").expect("parses");
        let values: Vec<String> = tokens
            .iter()
            .filter(|token| token.kind != TokenKind::Newline && token.kind != TokenKind::Eof)
            .map(|token| token.value.clone())
            .collect();
        assert_eq!(
            values,
            ["arr", ":=", "Array", "(", "a", ",", "b", "c", ",", "d", ")"]
        );
        // The space before the content of the second section is there.
        let b = tokens
            .iter()
            .position(|token| token.value == "b")
            .expect("the name");
        assert_eq!(tokens[b + 1].value, "c");
        assert!(tokens[b + 1].spaced);
    }

    #[test]
    fn the_lines_of_a_text_that_hold_sections_are_counted() {
        // The section of a text counts its lines, and the next section that
        // follows it finds the line of the script where it belongs: a line
        // that is not there is answered with a line that joins nothing and
        // not with a panic.
        assert_eq!(
            values("Var := \"\n(\na\n)\n(Join\nb\n)\"\nVar2 :=\n(\n1\n+ 2\n)"),
            ["Var", ":=", "ab", "Var2", ":=", "1", "+", "2"]
        );
    }

    #[test]
    fn a_section_that_is_not_closed_names_the_text_that_it_merged() {
        // p16: the text section is named with the line that was read.
        let error = tokenize("Var := \"\n(\nA line of text.\n").expect_err("does not parse");
        assert_eq!(
            error.message,
            "Missing \")\"\n     Specifically: Var := \"A line of text."
        );
        // p18: the source section is named with the line and the lines of
        // the section.
        let error =
            tokenize("Var :=\n(\nA line of text.\nAnother line.").expect_err("does not parse");
        assert_eq!(
            error.message,
            "Missing \")\"\n     Specifically: Var :=A line of text.\nAnother line."
        );
    }

    #[test]
    fn the_option_that_v2_does_not_know_is_refused() {
        // p17: the option that is not one of the options is named.
        let error = tokenize("Var := \"\n(Bogus\nA line.\n)\"").expect_err("does not parse");
        assert_eq!(error.message, "Invalid option.\n     Specifically: Bogus");
    }

    #[test]
    fn the_end_of_a_line_of_windows_is_not_an_option() {
        // Measured on the binary of the v2.0.33: the end of a line is not a
        // part of the options of a section, and the last line of a script of
        // Windows ends with a carriage return. The `Comments` is an option
        // that v2 knows, and the carriage return is not one that it does not.
        let tokens = tokenize("Var := \"\r\n(Comments\r\nA line.\r\n)\"\r\n")
            .expect("the script of Windows parses");
        assert!(
            tokens.iter().any(|token| token.value.contains("A line.")),
            "the text of the section is read: {:?}",
            tokens
        );
    }

    #[test]
    fn block_comment_closing_at_end_of_line_closes_cleanly() {
        assert_eq!(
            values("/*hello\n{\n}*/\nx := 1"),
            ["x", ":=", "1"]
        );
    }

    #[test]
    fn warn_mode_shorthand_is_v2_1_only() {
        assert!(tokenize_with_lines("#Warn StdOut\n", crate::dialect::v2_1()).is_ok());
        assert!(tokenize_with_lines("#Warn StdOut\n", crate::dialect::v2()).is_err());
        assert!(tokenize_with_lines("#Warn StdOut\n", crate::dialect::v1()).is_err());
    }

    #[test]
    fn v1_leading_comma_multiline_string_continues_across_lines() {
        let src = "s := \"1,2\n  ,3,4\"\nx := 1\n";
        let (tokens, _) = tokenize_with_lines(src, crate::dialect::v1()).expect("v1 continues");
        assert!(tokens.iter().any(|t| t.value == "1,2,3,4"));
        let x_tok = tokens.iter().find(|t| t.value == "x").expect("x token");
        assert_eq!(x_tok.line, 3);

        let (h1_tokens, _) = tokenize_with_lines(src, crate::dialect::h1()).expect("h1 continues");
        assert!(h1_tokens.iter().any(|t| t.value == "1,2,3,4"));

        // Unclosed without comma still emits UnclosedText in v1.
        let unclosed_v1 = tokenize_with_lines("s := \"abc\ndef\n", crate::dialect::v1())
            .expect("v1 lexer emits UnclosedText")
            .0;
        assert!(unclosed_v1.iter().any(|t| t.kind == TokenKind::UnclosedText));

        // v2 keeps rejecting multi-line leading-comma string literals.
        let v2_tokens = tokenize_with_lines(src, crate::dialect::v2())
            .expect("lexer emits UnclosedText for v2")
            .0;
        assert!(v2_tokens.iter().any(|t| t.kind == TokenKind::UnclosedText));
    }

    #[test]
    fn wave4_v1_and_v2_lexer_dialect_rules() {
        let v1 = crate::dialect::v1();
        let v2 = crate::dialect::v2();

        // v1 multi-line /* only closes on a line starting with */.
        assert!(
            tokenize_with_lines("/*\nchar *name; /* inline */\nx := 1\n*/\ny := 2\n", v1)
                .expect("v1 block comment")
                .0
                .iter()
                .all(|t| t.value != "name")
        );
        // v1 continuation section starting with `=` does not merge into `==`.
        let (eq_toks, _) = tokenize_with_lines("v =\n(\n====\n)\n", v1).expect("v1 eq section");
        assert_eq!(eq_toks[0].value, "v");
        assert_eq!(eq_toks[1].kind, TokenKind::Op);
        assert_eq!(eq_toks[1].value, "=");

        // v1 `#If (...)` remains Directive while `#ctrls = 3` and `#fn(1)` are identifiers.
        let (dir_toks, _) = tokenize_with_lines("#If (x = 1)\n", v1).expect("#If directive");
        assert_eq!(dir_toks[0].kind, TokenKind::Directive);
        let (var_toks, _) = tokenize_with_lines("#ctrls = 3\n", v1).expect("#ctrls var");
        assert_eq!(var_toks[0].kind, TokenKind::Name);
        assert_eq!(var_toks[0].value, "#ctrls");

        // v1 `?` in variable name before `=` does not swallow ternaries.
        let (q_toks, _) = tokenize_with_lines("MoveMouse? = n\nx := a ? b : c\n", v1).expect("v1 ?");
        assert_eq!(q_toks[0].kind, TokenKind::Name);
        assert_eq!(q_toks[0].value, "MoveMouse?");
        assert!(q_toks.iter().any(|t| t.kind == TokenKind::Op && t.value == "?"));

        // v2 hotstring colon scan skips `: "a::b"` ternary branch.
        let (v2_toks, _) = tokenize_with_lines("x := a ? \"ok\"\n : \"a::b\"\n", v2).expect("v2 ternary");
        assert!(v2_toks.iter().any(|t| t.value == "a::b"));
    }

    #[test]
    fn large_comment_block_with_continuation_section_stays_linear() {
        let mut src = String::from("text :=\n");
        for _ in 0..10_000 {
            src.push_str("; comment\n\n");
        }
        src.push_str("(\nhello\n)\nx := 1\n");
        let (tokens, _) =
            tokenize_with_lines(&src, crate::dialect::v1()).expect("v1 continuation across comments");
        assert!(tokens.iter().any(|t| t.value.contains("hello")));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Name && t.value == "x"));
    }

    #[test]
    fn continuation_section_after_open_parens_tracks_open_delimiters() {
        let src = "x := (1 +\n(\n2\n) + 3)\ny := 4\n";
        let (tokens, _) = tokenize_with_lines(src, crate::dialect::v2()).expect("v2 continuation section");
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Name && t.value == "y"));
    }
}
