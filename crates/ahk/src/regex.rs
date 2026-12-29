//! A small regular expression engine.
//!
//! AutoHotkey uses PCRE. The language crate has to keep building for a
//! target that has no `std`, and there is no PCRE there: the engine is
//! here instead, a backtracking matcher over the subset of PCRE that the
//! v2 documentation names. The part that is not carried is named in the
//! error, so that a script knows what it asked for and does not get a
//! wrong answer instead.
//!
//! The subset is: the literals, the dot, the character classes with
//! their ranges and the named classes, the groups -- plain, non-capturing,
//! atomic (`(?>...)`), and named, in the three spellings of PCRE:
//! `(?<name>...)`, `(?'name'...)` and `(?P<name>...)` -- backreferences
//! (`\1`..`\9`, `\g{...}`, `\k<...>`, `(?P=...)`), look-around,
//! `(*MARK:...)`/`(*:...)`/`(*FAIL)`/`(*COMMIT)`/`(*THEN)`, inline flag
//! groups, alternation,
//! greedy/lazy/possessive repetitions with counts, anchors and word boundaries.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::mem;

/// The tables of the Unicode 6.0.0: the categories, the scripts and the
/// classes of the `(*UCP)`.
pub mod unicode;

/// Action returned by a PCRE callout callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutAction {
    /// Return 0: continue matching normally.
    Continue,
    /// Return > 0: fail this match point and backtrack.
    Fail,
    /// Return < 0: abort the entire match immediately.
    Abort,
}

/// One callout point referenced by a compiled pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalloutSpec {
    /// Callout number (`0..=255`; `255` for `C)` auto-callouts).
    pub number: u8,
    /// Explicit function name (`(?C1:MyFn)`, `(?C:MyFn)`, `(?CMyFn)`), or `None`
    /// for the default `pcre_callout` (`(?C)`, `(?C1)`, `C)`).
    pub name: Option<String>,
}

/// Policy controlling how `(?C...)` callout syntax is validated at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutSyntax {
    /// Pure PCRE syntax (`(?C)` or `(?C0..255)` only).
    PcreOnly,
    /// AutoHotkey v1 syntax: named callouts only accepted when function exists.
    AhkV1,
    /// AutoHotkey v2 syntax: accepts named callouts and defers callable lookup to runtime.
    AhkV2,
}

type CalloutHandler<'a> =
    dyn FnMut(&Match, u8, Option<&str>, usize) -> Result<CalloutAction, String> + 'a;

/// The most steps one match may take.
///
/// The budget sits beside the step budget of the runtime: a pattern
/// that runs away must not take the box with it.
pub const MAX_STEPS: usize = 200_000;

/// The deepest a call of a group may go.
///
/// The official binary answers that there is no match when a call goes
/// deeper than the stack of its matcher, and the engine answers the same:
/// the patterns whose recursion is a loop are refused when they compile,
/// and the ones whose loop is indirect stop here.
pub const THE_DEPTH_OF_THE_CALLS: usize = 200;

/// One item of a character class.
#[derive(Debug, Clone)]
enum ClassItem {
    /// A single character.
    Single(char),
    /// A range of characters, both ends included.
    Range(char, char),
    /// One of the named classes.
    Named(Named),
    /// A named class that is negated: `[:^alpha:]`.
    NotNamed(Named),
    /// A property of the Unicode: `\p{L}`, `\p{Greek}` and `\P{Nd}`.
    ///
    /// The tables are the ones of the Unicode 6.0.0 (`crate::regex::unicode`),
    /// and the `(*UCP)` does not change them: measured on the binary of
    /// v1.1.37.02, the `\p{Z}` holds the U+180E with the verb and without
    /// it. The name is kept rather than the table, because the table is a
    /// static that is looked up once per compile and the name is what the
    /// compiler holds.
    Property {
        /// The name of the property, the way the pattern spells it.
        name: String,
        /// Whether the character has to be in the property (`\p`) or out of
        /// it (`\P`).
        negated: bool,
    },
}

/// The named classes of a pattern.
#[derive(Debug, Clone, Copy)]
enum Named {
    /// The digits.
    Digit,
    /// The letters, the digits and the underscore.
    Word,
    /// The white space.
    Space,
    /// The letters and the digits: `[:alnum:]`.
    Alnum,
    /// The letters: `[:alpha:]`.
    Alpha,
    /// The characters of the ASCII: `[:ascii:]`.
    Ascii,
    /// The space and the tab: `[:blank:]`.
    Blank,
    /// The control characters: `[:cntrl:]`.
    Cntrl,
    /// The characters that print, the space not among them: `[:graph:]`.
    Graph,
    /// The small letters: `[:lower:]`.
    Lower,
    /// The characters that print, the space among them: `[:print:]`.
    Print,
    /// The punctuation: `[:punct:]`.
    Punct,
    /// The capital letters: `[:upper:]`.
    Upper,
    /// The hexadecimal digits: `[:xdigit:]`.
    Xdigit,
    /// Every character at all: the property `\p{Any}`.
    Any,
    /// The white space of `\s`.
    ///
    /// Measured on the binary of v1.1.37.02: the `\s` takes the space, the
    /// tab, the line feed, the form feed and the carriage return, and it
    /// does not take the vertical tab, where the POSIX class `[:space:]`
    /// takes it. Nothing outside the ASCII is taken.
    Whitespace,
    /// The vertical white space of `\v`.
    ///
    /// Measured on the binary of v1.1.37.02: the `\v` takes the line feed,
    /// the vertical tab, the form feed, the carriage return, the U+0085,
    /// the U+2028 and the U+2029, and it takes nothing else -- the space,
    /// the tab and the letter `v` are not in it.
    Vertical,
}

impl Named {
    /// Whether the character is in the class.
    ///
    /// `ucp` is the `(*UCP)` of the pattern: measured on the binary of
    /// v1.1.37.02, the `(*UCP)\d` holds the U+0663 and the `(*UCP)\w` holds
    /// the U+00E9, and every other class of the table is the one of the
    /// ASCII with the verb and without it.
    fn holds(self, character: char, ucp: bool) -> bool {
        if ucp {
            match self {
                Named::Digit => return unicode::is_a_digit(character),
                Named::Word => return unicode::is_a_word(character),
                Named::Whitespace => return unicode::is_a_space(character),
                _ => {}
            }
        }
        match self {
            Named::Digit => character.is_ascii_digit(),
            // Measured on the binary of v1.1.37.02: the `\w` and the POSIX
            // class `[:word:]` are the letters, the digits and the
            // underscore of the ASCII, so the U+0345, the U+05B0, the
            // U+0E31, the U+2160, the U+00B2 and the U+00AA are not word
            // characters.
            Named::Word => character.is_ascii_alphanumeric() || character == '_',
            // The POSIX class `[:space:]` is the one of the C: the space
            // and the five characters from the tab to the carriage return.
            Named::Space => matches!(
                character,
                ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r'
            ),
            Named::Whitespace => {
                matches!(character, ' ' | '\t' | '\n' | '\u{0C}' | '\r')
            }
            Named::Vertical => matches!(
                character,
                '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ),
            // The POSIX classes are the ones of the ASCII, the way PCRE
            // reads them when it is not asked for the properties.
            Named::Alnum => character.is_ascii_alphanumeric(),
            Named::Alpha => character.is_ascii_alphabetic(),
            Named::Ascii => character.is_ascii(),
            Named::Blank => character == ' ' || character == '\t',
            Named::Cntrl => character.is_ascii_control(),
            Named::Graph => character.is_ascii_graphic(),
            Named::Lower => character.is_ascii_lowercase(),
            Named::Print => character.is_ascii_graphic() || character == ' ',
            Named::Punct => character.is_ascii_punctuation(),
            Named::Upper => character.is_ascii_uppercase(),
            Named::Xdigit => character.is_ascii_hexdigit(),
            // The property `\p{Any}` holds every character: measured on the
            // binary of v1.1.37.02 it holds the newline that the `.` refuses
            // and a code point outside the BMP.
            Named::Any => true,
        }
    }
}

/// The class of an escape of a named class -- `\d`, `\D`, `\w`, `\W`,
/// `\s` and `\S` -- which is the named class itself, and the table of the
/// Unicode when the pattern asks for `(*UCP)`.
///
/// Measured on the binary of v1.1.37.02: the `(*UCP)\d` holds the U+0663,
/// the `(*UCP)\w` holds the U+00E9, the `(*UCP)[\w]` holds it too, and the
/// `(*UCP)\s` holds the U+00A0 and the tab and does not hold the vertical
/// tab. The negation of the class is the negation of the table: the
/// `(*UCP)\D` does not hold the U+0663.
fn the_class_of(named: Named, negated: bool, ucp: bool) -> Inst {
    let item = match (ucp, named) {
        (true, Named::Digit) => ClassItem::Property {
            name: "Nd".to_string(),
            negated: false,
        },
        (true, Named::Word) => ClassItem::Property {
            name: "Xwd".to_string(),
            negated: false,
        },
        (true, Named::Whitespace) => ClassItem::Property {
            // The `\s` of the `(*UCP)` is not the `Xps` of PCRE: measured
            // on the binary of v1.1.37.02, the `(*UCP)\s` does not hold
            // the vertical tab and the `\p{Xps}` does. The table of the
            // white space is the one of the rules: the `Zs` and the four
            // whitespace characters of the ASCII that the `\s` of the v1
            // holds.
            name: "Space".to_string(),
            negated: false,
        },
        _ => ClassItem::Named(named),
    };
    Inst::Class {
        negated,
        items: vec![item],
    }
}

/// The named class of the name of a POSIX class, when the name is one.
fn the_named_class_of_the_posix_name(name: &str) -> Option<Named> {
    Some(match name {
        "alnum" => Named::Alnum,
        "alpha" => Named::Alpha,
        "ascii" => Named::Ascii,
        "blank" => Named::Blank,
        "cntrl" => Named::Cntrl,
        "digit" => Named::Digit,
        "graph" => Named::Graph,
        "lower" => Named::Lower,
        "print" => Named::Print,
        "punct" => Named::Punct,
        "space" => Named::Space,
        "upper" => Named::Upper,
        "word" => Named::Word,
        "xdigit" => Named::Xdigit,
        _ => return None,
    })
}

/// One instruction of the program.
#[derive(Debug, Clone)]
enum Inst {
    /// Match one character.
    Char(char),
    /// Match any character but the end of the line.
    Any,
    /// Match one character of a class.
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
    /// Try the first branch, and the second when the first fails.
    Split(usize, usize),
    /// Go on.
    Jmp(usize),
    /// Remember where the thread is, for a group.
    Save(usize),
    /// The start of the text.
    AssertStart,
    /// The end of the text.
    AssertEnd,
    /// A word boundary, or the absence of one.
    AssertBoundary(bool),
    /// Change matching options (`(?i:...)`, `(?-i:...)`, `(?m:...)`, `(?s:...)`).
    SetOptions(Options),
    /// Zero-width lookahead (`(?=...)`, `(?!...)`) or lookbehind (`(?<=...)`, `(?<!...)`).
    LookAround {
        positive: bool,
        behind: bool,
        sub: Box<Regex>,
    },
    /// Atomic group (`(?>...)`) or possessive quantifier (`*+`, `++`, `?+`, `{m,n}+`):
    /// commits to the first match of `sub` and discards its internal backtrack states.
    ///
    /// `group` is the innermost group with more than one alternative that
    /// holds the atomic group: a `(*THEN)` that leaves the body of `sub`
    /// goes on with the alternative of that group that follows.
    Atomic {
        sub: Box<Regex>,
        group: Option<usize>,
    },
    /// Match the exact text previously captured by group `N` (1-based).
    Backref(usize),
    /// Named backreference placeholder resolved after compilation.
    BackrefNamed(String),
    /// Record a PCRE backtracking mark (`(*MARK:NAME)` or `(*:NAME)`).
    Mark(String),
    /// Reset the start of the reported match (`\K`).
    ResetStart,
    /// Unconditionally fail the current branch (`(*FAIL)` or `(*F)`).
    Fail,
    /// Remember where an iteration of a repetition starts.
    LoopMark,
    /// The end of an iteration of a repetition: when the iteration took
    /// nothing, the repetition ends and the thread goes to the place that
    /// follows it.
    LoopCheck(usize),
    /// The match is over where the verb sits: `(*ACCEPT)`.
    Accept,
    /// Nothing that was chosen before the verb is tried again: `(*PRUNE)`.
    Prune,
    /// Like `(*PRUNE)`, and on failure advances the outer bump-along start
    /// position to the cursor where `(*SKIP)` was executed.
    Skip,
    /// Like `(*SKIP)`, jumping the outer bump-along start position to the
    /// cursor where the named `(*MARK:name)` was passed (no-op if unset).
    SkipNamed(String),
    /// Nothing that was chosen before the verb is tried again, and the
    /// search ends when what comes after the verb does not match:
    /// `(*COMMIT)`.
    Commit,
    /// One alternative of a group that has more than one alternative.
    ///
    /// `group` names the group and `alt` the alternative; `first` is the
    /// place of the alternative, and `second` the place of the one that
    /// follows it when there is one. The thread keeps the alternatives that
    /// are open, so that a `(*THEN)` that fails knows which one is next.
    Alt {
        group: usize,
        alt: usize,
        first: usize,
        second: Option<usize>,
    },
    /// The verb `(*THEN)` and `(*THEN:name)`: `group` is the innermost group
    /// with more than one alternative that holds the verb, when the pattern
    /// has one.
    Then {
        group: Option<usize>,
    },
    /// One newline sequence: `\R`.
    NewlineSeq,
    /// The start of the subject text, whatever the options: `\A`.
    AssertStartOfSubject,
    /// The end of the text, whatever the options: `\z`.
    AssertEndOfText,
    /// The end of the text or before a single trailing newline, ignoring `D)`: `\Z`.
    AssertEndOrFinalNewline,
    /// The starting position of the current search (or end of previous match): `\G`.
    AssertFirstMatchPos,
    /// A call of the body of a group: `(?1)`, `(?+1)` and `(?-1)`.
    Call(usize),
    /// A call of the body of a group that is named: `(?&name)`, `(?P>name)`.
    CallNamed(String),
    /// Branch on a condition: the choice is made once, and the branch that
    /// was not chosen is not tried.
    BranchOn {
        condition: Condition,
        yes: usize,
        no: usize,
    },
    /// Branch on a condition that names a group.
    BranchOnNamed {
        name: String,
        yes: usize,
        no: usize,
    },
    /// Branch on an assertion: `(?(?=...)then|else)`.
    BranchOnLook {
        positive: bool,
        behind: bool,
        sub: Box<Regex>,
        yes: usize,
        no: usize,
    },
    /// PCRE callout (`(?C...)` or `C)` auto-callout).
    Callout {
        number: u8,
        name: Option<String>,
    },
    /// The match is complete.
    Match,
}

/// The condition of a conditional group.
#[derive(Debug, Clone, Copy)]
enum Condition {
    /// The group took part in the match.
    Group(usize),
    /// The whole pattern is being called (`(?(R)` and `(?(R0)`), or the
    /// group is (`(?(R1)`).
    Recursion(Option<usize>),
}

/// Sentinel for an unset capture slot in compact `u32` capture storage.
const NO_CAP: u32 = u32::MAX;

/// One thread of the backtracking matcher.
#[derive(Debug, Clone)]
struct Thread {
    /// Where the thread is in the program.
    pc: usize,
    /// Where the thread is in the text.
    sp: usize,
    /// Compact capture group start/end offsets (`NO_CAP` = unset); stores up
    /// to 5 capture groups (12 slots = 48 B) inline without heap allocation.
    caps: crate::bpath_prim::SmallBuf<u32, 12>,
    /// Active matching options for this thread.
    options: Options,
    /// Most recent `(*MARK:NAME)` / `(*:NAME)` passed on this branch.
    mark: Option<String>,
    /// Positions recorded by `(*MARK:NAME)` for `(*SKIP:NAME)`.
    mark_positions: Vec<(String, usize)>,
    /// Match start override recorded by `\K`.
    reset_start: Option<usize>,
    /// Where the iterations of the repetitions that are open started.
    loops: Vec<usize>,
    /// The groups whose body is being called.
    calls: Vec<usize>,
    /// The alternatives of the groups that are open, the innermost last:
    /// the group, the alternative, the number of the thread that was made
    /// when the alternative was entered, and whether an alternative
    /// follows it.
    alts: Vec<(usize, usize, usize, bool)>,
    /// The `(*THEN)` that the thread passed, when it passed one.
    then: TheThen,
    /// The number the next thread got when the verb was passed: the threads
    /// that were made after it are the ones that the verb still has to try.
    then_seq: usize,
    /// The alternatives that were open when the verb was passed: a group with
    /// alternatives that was entered after it is the one that takes the verb.
    then_depth: usize,
    /// Whether the thread passed a `(*PRUNE)` or a `(*SKIP)`.
    pruned: bool,
    /// Whether the thread passed a `(*COMMIT)`.
    committed: bool,
    /// The order the thread was made in.
    seq: usize,
}

/// The `(*THEN)` that a thread passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum TheThen {
    /// The thread passed none.
    #[default]
    None,
    /// The thread passed one, and the innermost group with more than one
    /// alternative that holds it is this one; `None` when no group with
    /// more than one alternative holds it.
    Passed(Option<usize>),
}

/// Scratch buffers reused across start positions inside regex execution.
#[derive(Default)]
pub struct MatchScratch {
    current: Vec<Thread>,
    next: Vec<Thread>,
    /// O(1)-reset visited `(pc, sp)` generation stamp (`bpath-rs::GenStamp`)
    /// eliminating duplicate/exponential backtracking subtrees on pure patterns.
    failed: crate::bpath_prim::GenStamp,
    /// When set, disables `(pc, sp)` memoization so differential tests and
    /// fuzzers can verify memoized execution against plain backtracking.
    disable_memo: bool,
}

impl MatchScratch {
    /// Allocate empty scratch buffers; backing storage grows only if needed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocate scratch buffers with `(pc, sp)` memoization disabled.
    pub fn new_unmemoized() -> Self {
        Self {
            disable_memo: true,
            ..Self::default()
        }
    }
}

/// What a match tells the pattern that asked for it.
#[derive(Debug, Clone, Copy, Default)]
struct TheNews {
    /// A `(*COMMIT)` was passed and nothing matched afterwards: the search
    /// ends, and no other place of the text is tried.
    committed: bool,
    /// A `(*THEN)` left the pattern: the alternative that follows the
    /// sub-pattern is the one that is tried next.
    then: bool,
    /// Bump-along start override recorded by `(*SKIP)` / `(*SKIP:name)`.
    skip_to: Option<usize>,
}

/// The characters that the convention `(*ANY)` holds.
const THE_NEWLINES_OF_ANY: [char; 7] = [
    '\r',
    '\n',
    '\u{0B}',
    '\u{0C}',
    '\u{85}',
    '\u{2028}',
    '\u{2029}',
];

/// The convention of the newlines of a pattern.
///
/// A pattern that names no convention answers the one of the engine itself,
/// so that the patterns that were taken before the verbs were carried keep
/// the answer they had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Newline {
    /// The convention of the engine: the line feed, and the pair in front of
    /// a `$` of a pattern of many lines.
    #[default]
    Engine,
    /// `(*CR)`: the carriage return.
    Cr,
    /// `(*LF)`: the line feed.
    Lf,
    /// `(*CRLF)`: the pair of the carriage return and of the line feed.
    CrLf,
    /// `(*ANYCRLF)`: the carriage return, the line feed and the pair.
    AnyCrLf,
    /// `(*ANY)`: every newline of the Unicode.
    Any,
}

impl Newline {
    /// Whether the dot takes the character at `at`.
    fn the_dot_refuses(self, chars: &[char], at: usize) -> bool {
        let Some(character) = chars.get(at) else {
            return true;
        };
        match self {
            Newline::Engine => *character == '\n',
            Newline::Lf => *character == '\n',
            Newline::Cr => *character == '\r',
            // Measured on the binary of v1.1.37.02: the `\r.` of `a\r\nb`
            // takes the line feed of the pair and answers the place two, so
            // the dot refuses the carriage return that starts a pair and
            // not the line feed of it.
            Newline::CrLf => *character == '\r' && chars.get(at + 1) == Some(&'\n'),
            Newline::AnyCrLf => *character == '\r' || *character == '\n',
            Newline::Any => THE_NEWLINES_OF_ANY.contains(character),
        }
    }

    /// Whether a newline of the convention ends at `at`: the place that a
    /// `^` of a pattern of many lines sits behind.
    fn a_newline_ends_at(self, chars: &[char], at: usize) -> bool {
        if at == 0 {
            return false;
        }
        let before = chars[at - 1];
        match self {
            Newline::Engine => before == '\n',
            Newline::Lf => before == '\n',
            Newline::Cr => before == '\r',
            // Measured on the binary of v1.1.37.02: the `m)^` of `a\r\nb`
            // does not sit between the carriage return and the line feed of
            // the pair, so the `^` sits behind the pair and nowhere else.
            Newline::CrLf => before == '\n' && at > 1 && chars[at - 2] == '\r',
            Newline::AnyCrLf => {
                if before == '\r' && chars.get(at) == Some(&'\n') {
                    false
                } else {
                    before == '\r' || before == '\n'
                }
            }
            Newline::Any => {
                if before == '\r' && chars.get(at) == Some(&'\n') {
                    false
                } else {
                    THE_NEWLINES_OF_ANY.contains(&before)
                }
            }
        }
    }

    /// Whether a newline of the convention starts at `at`: the place that a
    /// `$` of a pattern of many lines sits in front of.
    fn a_newline_starts_at(self, chars: &[char], at: usize) -> bool {
        let Some(character) = chars.get(at) else {
            return false;
        };
        match self {
            Newline::Engine => {
                *character == '\n' || (*character == '\r' && chars.get(at + 1) == Some(&'\n'))
            }
            Newline::Lf => *character == '\n',
            Newline::Cr => *character == '\r',
            Newline::CrLf => *character == '\r' && chars.get(at + 1) == Some(&'\n'),
            Newline::AnyCrLf => *character == '\r' || *character == '\n',
            Newline::Any => THE_NEWLINES_OF_ANY.contains(character),
        }
    }

    /// Whether the text that starts at `at` is the one newline of the
    /// convention that ends the text: the place that a `$` of a pattern of
    /// one line sits in front of.
    fn the_last_newline_starts_at(self, chars: &[char], at: usize) -> bool {
        let Some(character) = chars.get(at) else {
            return false;
        };
        let end = chars.len();
        match self {
            Newline::Engine => false,
            Newline::Lf => at + 1 == end && *character == '\n',
            Newline::Cr => at + 1 == end && *character == '\r',
            Newline::CrLf => {
                at + 2 == end && *character == '\r' && chars.get(at + 1) == Some(&'\n')
            }
            Newline::AnyCrLf | Newline::Any => {
                let one = at + 1 == end
                    && if self == Newline::AnyCrLf {
                        *character == '\r' || *character == '\n'
                    } else {
                        THE_NEWLINES_OF_ANY.contains(character)
                    };
                let pair =
                    at + 2 == end && *character == '\r' && chars.get(at + 1) == Some(&'\n');
                one || pair
            }
        }
    }
}

/// The options of a regular expression.
///
/// AutoHotkey spells options ahead of the pattern with a closing parenthesis
/// (`i)abc`, `im)^foo`, `is)a.*b`, `O)foo`, `P)foo`), and PCRE also allows
/// leading inline flags such as `(?i)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub ignore_case: bool,
    /// The convention of the newlines.
    pub newline: Newline,
    /// `(*BSR_ANYCRLF)`: `\R` takes only the carriage return, the line feed
    /// and the pair.
    pub bsr_anycrlf: bool,
    /// `(*UCP)`: the `\w`, the `\d`, the `\s` and the `\b` are the ones of
    /// the Unicode. Measured on the binary of v1.1.37.02, the `(*UCP)\d`
    /// holds the U+0663 and the `\d` does not, and the verb holds for the
    /// whole pattern.
    pub ucp: bool,
    pub multiline: bool,
    pub dotall: bool,
    pub ungreedy: bool,
    pub anchored: bool,
    pub dollar_endonly: bool,
    pub extended: bool,
    pub object_mode: bool,
    pub position_mode: bool,
    pub dupnames: bool,
    pub auto_callout: bool,
}

/// A pattern that has been compiled.
#[derive(Debug, Clone)]
pub struct Regex {
    program: Vec<Inst>,
    /// The number of the groups, the whole one included.
    groups: usize,
    /// The name of each group, by the number of it; the whole match has
    /// none.
    names: Vec<Option<String>>,
    /// The options parsed from the front of the pattern.
    options: Options,
    /// The body of each capturing group, for the calls.
    bodies: Vec<(usize, Vec<Inst>)>,
    /// The first character that every match of the pattern starts with,
    /// when the compiler of the official binary knows it.
    first_char: Option<TheFirstChar>,
    /// Whether the pattern asks for `(*NO_START_OPT)`.
    no_start_opt: bool,
    /// Mandatory `$`-anchored literal suffix alternatives at EOF, if statically provable.
    required_end_alts: Option<RequiredEndAlts>,
    /// Callouts referenced by this compiled pattern.
    callouts: Vec<CalloutSpec>,
    /// Whether this program uses only pure regular instructions whose `(pc, sp)`
    /// failure states can be memoized via `GenStamp` without affecting PCRE
    /// backtracking semantics.
    can_memoize: bool,
}

/// Pure regular subset safe for DFS `(pc, sp)` failure memoization.
fn program_is_memoizable(program: &[Inst]) -> bool {
    program.iter().all(|inst| {
        matches!(
            inst,
            Inst::Char(_)
                | Inst::Any
                | Inst::Class { .. }
                | Inst::Split(_, _)
                | Inst::Jmp(_)
                | Inst::Save(_)
                | Inst::AssertStart
                | Inst::AssertEnd
                | Inst::AssertBoundary(_)
                | Inst::AssertStartOfSubject
                | Inst::AssertEndOfText
                | Inst::AssertEndOrFinalNewline
                | Inst::AssertFirstMatchPos
                | Inst::NewlineSeq
                | Inst::Accept
                | Inst::Fail
                | Inst::Match
                | Inst::Alt { .. }
        )
    })
}

#[derive(Debug, Clone)]
struct RequiredEndAlts {
    branches: Vec<Vec<char>>,
    caseless: bool,
    allow_trailing_nl: bool,
}

impl RequiredEndAlts {
    fn any_branch_matches(&self, prefix: &[char]) -> bool {
        self.branches.iter().any(|suffix| {
            let Some(start) = prefix.len().checked_sub(suffix.len()) else {
                return false;
            };
            prefix[start..].iter().zip(suffix.iter()).all(|(&actual, &pat)| {
                actual == pat || (self.caseless && the_pattern_character_holds(pat, actual))
            })
        })
    }

    fn matches_haystack(&self, chars: &[char], options: Options) -> bool {
        if self.any_branch_matches(chars) {
            return true;
        }
        if self.allow_trailing_nl {
            if let Some(pos) = chars.len().checked_sub(1)
                && options.newline.the_last_newline_starts_at(chars, pos)
                && self.any_branch_matches(&chars[..pos])
            {
                return true;
            }
            if let Some(pos) = chars.len().checked_sub(2)
                && options.newline.the_last_newline_starts_at(chars, pos)
                && self.any_branch_matches(&chars[..pos])
            {
                return true;
            }
        }
        false
    }
}

/// The first character that every match of a pattern starts with.
///
/// The compiler of PCRE answers it while it compiles the pattern, and the
/// matcher skips the places of the text that do not hold it, so that a
/// `(*COMMIT)` that fails in a place that is never tried does not end the
/// search. The engine tries every place, and asks the same question to
/// decide whether the search ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TheFirstChar {
    /// The character of the pattern.
    character: char,
    /// Whether the case of the character is not taken into account.
    caseless: bool,
}

impl TheFirstChar {
    /// Whether the character of a place of the text is the one that the
    /// pattern starts with.
    fn holds(self, actual: char) -> bool {
        actual == self.character
            || (self.caseless && the_pattern_character_holds(self.character, actual))
    }
}

fn extract_required_end_alts(
    program: &[Inst],
    options: Options,
    no_start_opt: bool,
) -> Option<RequiredEndAlts> {
    if options.multiline || no_start_opt {
        return None;
    }
    if program.iter().any(|inst| {
        matches!(
            inst,
            Inst::Accept
                | Inst::Prune
                | Inst::Skip
                | Inst::SkipNamed(_)
                | Inst::Commit
                | Inst::Then { .. }
                | Inst::Fail
                | Inst::Call(_)
                | Inst::CallNamed(_)
                | Inst::SetOptions(_)
        )
    }) {
        return None;
    }
    let mut anchor_idx = program.len().checked_sub(1)?;
    if !matches!(program.get(anchor_idx), Some(Inst::Match)) {
        return None;
    }
    while anchor_idx > 0 && matches!(program.get(anchor_idx - 1), Some(Inst::Save(_))) {
        anchor_idx -= 1;
    }
    anchor_idx = anchor_idx.checked_sub(1)?;
    let allow_trailing_nl = match program.get(anchor_idx) {
        Some(Inst::AssertEnd) => !options.dollar_endonly,
        Some(Inst::AssertEndOfText) => false,
        Some(Inst::AssertEndOrFinalNewline) => true,
        _ => return None,
    };

    let mut tail_end = anchor_idx;
    while tail_end > 0 && matches!(program.get(tail_end - 1), Some(Inst::Save(_))) {
        tail_end -= 1;
    }
    if tail_end == 0 {
        return None;
    }

    // Collect trailing literal characters (right before `tail_end`).
    let mut suffix_tail: Vec<char> = Vec::new();
    let mut cur = tail_end;
    while cur > 0 {
        match program.get(cur - 1) {
            Some(Inst::Char(c)) => {
                suffix_tail.push(*c);
                cur -= 1;
            }
            _ => break,
        }
    }
    suffix_tail.reverse();

    // Check if an `Inst::Alt` alternation ends at `cur` (last instruction is `Jmp(cur)`).
    let (alt_start, mut branches) = if let Some(Inst::Jmp(target)) = cur.checked_sub(1).and_then(|i| program.get(i))
        && *target == cur
    {
        // Locate the first `Inst::Alt { alt: 0, .. }` whose chain lands on `cur - 1`.
        let mut found_alt: Option<(usize, Vec<Vec<char>>)> = None;
        for start in 0..cur {
            let Some(Inst::Alt {
                group,
                alt: 0,
                first,
                second: Some(second_start),
            }) = program.get(start)
            else {
                continue;
            };
            let mut next_alt = *second_start;
            let mut branch_pcs = vec![*first];
            let mut valid_chain = true;
            loop {
                match program.get(next_alt) {
                    Some(Inst::Alt {
                        group: g,
                        first: f,
                        second: Some(nxt),
                        ..
                    }) if g == group => {
                        branch_pcs.push(*f);
                        next_alt = *nxt;
                    }
                    Some(Inst::Alt {
                        group: g,
                        first: f,
                        second: None,
                        ..
                    }) if g == group => {
                        branch_pcs.push(*f);
                        break;
                    }
                    _ => {
                        valid_chain = false;
                        break;
                    }
                }
            }
            if !valid_chain || branch_pcs.len() > 512 {
                continue;
            }
            let mut extracted: Vec<Vec<char>> = Vec::with_capacity(branch_pcs.len());
            let mut ok = true;
            let mut saw_last_jmp_at_cur = false;
            for &b_start in &branch_pcs {
                let mut pc = b_start;
                let mut chars_branch = Vec::new();
                loop {
                    match program.get(pc) {
                        Some(Inst::Char(c)) => {
                            chars_branch.push(*c);
                            pc += 1;
                        }
                        Some(Inst::Save(_)) | Some(Inst::ResetStart) => pc += 1,
                        Some(Inst::Jmp(tgt)) if *tgt == cur => {
                            if pc + 1 == cur {
                                saw_last_jmp_at_cur = true;
                            }
                            break;
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok || (chars_branch.is_empty() && suffix_tail.is_empty()) {
                    ok = false;
                    break;
                }
                chars_branch.extend_from_slice(&suffix_tail);
                extracted.push(chars_branch);
            }
            if ok && saw_last_jmp_at_cur {
                found_alt = Some((start, extracted));
                break;
            }
        }
        match found_alt {
            Some(pair) => pair,
            None => {
                if suffix_tail.is_empty() {
                    return None;
                }
                (cur, vec![suffix_tail])
            }
        }
    } else if !suffix_tail.is_empty() {
        (cur, vec![suffix_tail])
    } else {
        return None;
    };

    // Soundness proof: every execution that can reach `Match` must pass through
    // `alt_start` (no jump or branch in `0..alt_start` may jump past `alt_start`).
    let can_bypass = program[..alt_start].iter().any(|inst| match inst {
        Inst::Jmp(t) | Inst::LoopCheck(t) => *t > alt_start,
        Inst::Split(a, b) => *a > alt_start || *b > alt_start,
        Inst::Alt { first, second, .. } => {
            *first > alt_start || second.is_some_and(|s| s > alt_start)
        }
        Inst::BranchOn { yes, no, .. }
        | Inst::BranchOnNamed { yes, no, .. }
        | Inst::BranchOnLook { yes, no, .. } => *yes > alt_start || *no > alt_start,
        _ => false,
    });
    if can_bypass {
        return None;
    }
    if branches.is_empty() || branches.iter().any(|b| b.is_empty()) {
        return None;
    }
    Some(RequiredEndAlts {
        branches: {
            // Deduplicate identical branches if any.
            branches.sort();
            branches.dedup();
            branches
        },
        caseless: options.ignore_case,
        allow_trailing_nl,
    })
}

impl Regex {
    /// Compile a pattern.
    ///
    /// The failure names what the engine could not carry, so that the
    /// script knows the difference between a pattern that is wrong and a
    /// pattern that is out of the subset.
    pub fn new(pattern: &str) -> Result<Regex, String> {
        // The pattern that the official binary hands to PCRE is the one
        // without the options that AutoHotkey spells ahead of it, and the
        // failures are the ones of PCRE: the message carries the number of
        // the error and the offset in the units of the UTF-16 text of that
        // pattern. The inline flags of PCRE (`(?i)abc`) are a part of the
        // pattern that is compiled, so they are checked and only taken out
        // of the pattern that the engine compiles.
        Self::new_with_the_newline(pattern, Newline::Engine)
    }

    /// Compile a pattern whose default newline is not the one of the engine.
    ///
    /// Measured on the binary of v1.1.37.02: the `RegExMatch` of the v1 hands
    /// the pattern to a PCRE whose convention is the pair of the carriage
    /// return and of the line feed -- the `a.` of `a\r\nb` finds nothing,
    /// the `a$` of `a\r\n` finds the `a`, and the `m` of AutoHotkey asks
    /// for the line feed alone. The engine was written against the line
    /// feed, which is the convention of the v2, so the v1 asks for the pair
    /// here and the convention of the pattern itself -- `(*CR)`, `(*LF)`,
    /// `m)` and the like -- still wins over it.
    pub fn new_with_the_newline(pattern: &str, newline: Newline) -> Result<Regex, String> {
        Self::new_for_dialect(pattern, newline, true, CalloutSyntax::PcreOnly, None)
    }

    /// Compile a pattern with dialect-specific option and callout rules.
    pub fn new_for_dialect(
        pattern: &str,
        newline: Newline,
        allow_v1_options: bool,
        callout_syntax: CalloutSyntax,
        known_callout_fn: Option<&dyn Fn(&str) -> bool>,
    ) -> Result<Regex, String> {
        let (pcre_pattern, options) =
            split_the_ahk_options_with_newline(pattern, newline, allow_v1_options);
        check_the_pattern_with_callouts(
            pcre_pattern,
            options.dupnames,
            callout_syntax,
            known_callout_fn,
        )?;
        let options = apply_the_option_verbs(pcre_pattern, options);
        let (pattern, options) = strip_the_inline_flags(pcre_pattern, options);
        let chars: Vec<char> = pattern.chars().collect();
        let mut compiler = Compiler::new(
            &chars,
            0,
            0,
            vec![None],
            options,
            Vec::new(),
            0,
        );
        compiler.callout_syntax = callout_syntax;
        compiler.compile()?;
        let mut callouts = compiler.callouts;
        if options.auto_callout
            && !callouts
                .iter()
                .any(|c| c.number == 255 && c.name.is_none())
        {
            callouts.push(CalloutSpec {
                number: 255,
                name: None,
            });
        }
        let no_start_opt = compiler.no_start_opt || !callouts.is_empty();
        let ucp = compiler.ucp;
        // The whole match is a group too, and it is the first one.
        let groups = compiler.groups + 1;
        // The whole match is a group of its own: it starts at the place
        // the save sits, and ends where the second save is.
        let mut program = vec![Inst::Save(0)];
        program.extend(shift_block(&compiler.program, 1));
        program.push(Inst::Save(1));
        program.push(Inst::Match);
        let names = compiler.names;
        let mut bodies = compiler.bodies;
        // Group 0 is the whole pattern body, for `(?R)` / `(?0)` recursion.
        bodies.push((0, compiler.program.clone()));
        for (_, body) in bodies.iter_mut() {
            resolve_named_backrefs(body, &names)?;
            resolve_the_named_calls(body, &names)?;
        }
        resolve_named_backrefs(&mut program, &names)?;
        resolve_the_named_calls(&mut program, &names)?;
        let first_char = if !callouts.is_empty() {
            None
        } else {
            match compiler.first {
                First::Is(character, caseless) => Some(TheFirstChar {
                    character,
                    caseless,
                }),
                _ => None,
            }
        };
        let options = Options { ucp, ..options };
        let required_end_alts = if !callouts.is_empty() {
            None
        } else {
            extract_required_end_alts(&program, options, no_start_opt)
        };
        let can_memoize = program_is_memoizable(&program);
        Ok(Regex {
            program,
            groups,
            names,
            options,
            bodies,
            first_char,
            no_start_opt,
            required_end_alts,
            callouts,
            can_memoize,
        })
    }

    pub fn callouts(&self) -> &[CalloutSpec] {
        &self.callouts
    }

    /// Whether this pattern contains any callout points.
    pub fn has_callouts(&self) -> bool {
        !self.callouts.is_empty()
    }

    /// The options parsed from the pattern.
    pub fn options(&self) -> Options {
        self.options
    }

    pub fn group_count(&self) -> usize {
        self.groups
    }

    /// The name of a group, by the number of it.
    ///
    /// The whole match has no name, and neither has a group that the
    /// pattern did not name.
    pub fn name_of(&self, group: usize) -> Option<&str> {
        self.names.get(group)?.as_deref()
    }

    /// The number of the group a name belongs to.
    ///
    /// The name is matched the way PCRE matches it: without regard to the
    /// case. A pattern with two groups of the same name answers the first
    /// one, which is the one PCRE numbers first.
    pub fn group_number(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|candidate| {
            candidate
                .as_deref()
                .map(|candidate| candidate.eq_ignore_ascii_case(name))
                .unwrap_or(false)
        })
    }

    /// The first match in the text, and where it is.
    ///
    /// The position counts from one, the way AutoHotkey counts them,
    /// and the answer is `None` when there is no match at all.
    pub fn find(&self, text: &str) -> Result<Option<Match>, String> {
        self.find_at(text, 0)
    }

    /// Execute `find` with `(pc, sp)` memoization explicitly disabled, used by
    /// metamorphic and differential fuzzers to cross-check `GenStamp` pruning.
    pub fn find_unmemoized(&self, text: &str) -> Result<Option<Match>, String> {
        let chars: Vec<char> = text.chars().collect();
        let mut scratch = MatchScratch::new_unmemoized();
        self.find_at_chars_scratch(&chars, 0, &mut scratch)
    }

    /// Total number of capture slots (`1 + capturing_subpatterns`).
    pub fn groups_count(&self) -> usize {
        self.groups
    }

    /// The match that starts at a place.
    pub fn find_at(&self, text: &str, start: usize) -> Result<Option<Match>, String> {
        let chars: Vec<char> = text.chars().collect();
        self.find_at_chars(&chars, start)
    }

    /// The match that starts at a character index in an already-collected slice.
    pub fn find_at_chars(&self, chars: &[char], start: usize) -> Result<Option<Match>, String> {
        let mut scratch = MatchScratch::new();
        self.find_at_chars_scratch(chars, start, &mut scratch)
    }

    /// The match that starts at `start` in `chars`, reusing `scratch` buffers.
    pub fn find_at_chars_scratch(
        &self,
        chars: &[char],
        start: usize,
        scratch: &mut MatchScratch,
    ) -> Result<Option<Match>, String> {
        self.find_at_chars_scratch_with_callout(chars, start, scratch, None)
    }

    /// The match that starts at `start` in `chars` with an optional PCRE callout handler.
    pub fn find_at_chars_scratch_with_callout(
        &self,
        chars: &[char],
        start: usize,
        scratch: &mut MatchScratch,
        mut callout: Option<&mut CalloutHandler<'_>>,
    ) -> Result<Option<Match>, String> {
        let start = start.min(chars.len());
        if let Some(ref end_alts) = self.required_end_alts
            && !end_alts.matches_haystack(chars, self.options)
        {
            return Ok(None);
        }
        let end = if self.options.anchored {
            start
        } else {
            chars.len()
        };
        let the_start_is_the_dot = !self.options.dotall
            && self.options.newline == Newline::CrLf
            && matches!(self.program.get(1), Some(Inst::Any));
        let mut at = start;
        while at <= end {
            if the_start_is_the_dot
                && at > 0
                && at < chars.len()
                && chars[at] == '\n'
                && chars[at - 1] == '\r'
            {
                at += 1;
                continue;
            }
            if !self.the_place_is_tried(chars, at) {
                at += 1;
                continue;
            }
            let mut news = TheNews::default();
            if let Some(found) = self.exec_with_end_scratch(
                chars,
                at,
                start,
                None,
                None,
                self.options,
                &self.bodies,
                &[],
                0,
                &mut news,
                scratch,
                false,
                callout.as_deref_mut(),
            )? {
                return Ok(Some(found));
            }
            if news.committed {
                // The `(*COMMIT)` or callout abort ends the search:
                // no other place of the text is tried.
                return Ok(None);
            }
            if let Some(skip_to) = news.skip_to
                && skip_to > at
            {
                at = skip_to;
                continue;
            }
            at += 1;
        }
        Ok(None)
    }

    /// The match that starts at `at` and takes at least one character.
    pub fn find_at_chars_non_empty_at(
        &self,
        chars: &[char],
        at: usize,
        scratch: &mut MatchScratch,
    ) -> Result<Option<Match>, String> {
        self.find_at_chars_non_empty_at_with_callout(chars, at, scratch, None)
    }

    /// The match that starts at `at` and takes at least one character, with a callout handler.
    pub fn find_at_chars_non_empty_at_with_callout(
        &self,
        chars: &[char],
        at: usize,
        scratch: &mut MatchScratch,
        callout: Option<&mut CalloutHandler<'_>>,
    ) -> Result<Option<Match>, String> {
        if at >= chars.len() {
            return Ok(None);
        }
        if let Some(ref end_alts) = self.required_end_alts
            && !end_alts.matches_haystack(chars, self.options)
        {
            return Ok(None);
        }
        if !self.the_place_is_tried(chars, at) {
            return Ok(None);
        }
        let mut news = TheNews::default();
        self.exec_with_end_scratch(
            chars,
            at,
            at,
            None,
            None,
            self.options,
            &self.bodies,
            &[],
            0,
            &mut news,
            scratch,
            true,
            callout,
        )
    }

    /// Whether the official binary tries a place of the text.
    ///
    /// The matcher of PCRE skips the places that cannot start a match when
    /// the compiler told it what the first character of the pattern has to
    /// be, and `(*NO_START_OPT)` asks it to try every place. A `(*COMMIT)`
    /// that fails in a place that is never tried does not end the search.
    fn the_place_is_tried(&self, chars: &[char], at: usize) -> bool {
        if self.no_start_opt || self.options.anchored {
            return true;
        }
        match (self.first_char, chars.get(at)) {
            (Some(first), Some(actual)) => first.holds(*actual),
            _ => true,
        }
    }

    /// The match of the whole text, when the pattern covers it.
    pub fn matches_whole(&self, text: &str) -> Result<bool, String> {
        let chars: Vec<char> = text.chars().collect();
        let mut news = TheNews::default();
        let Some(found) = self.exec(&chars, 0, &mut news)? else {
            return Ok(false);
        };
        Ok(found.caps[1] == Some(chars.len()))
    }

    /// Run the program from a place in the text.
    fn exec(
        &self,
        chars: &[char],
        start: usize,
        news: &mut TheNews,
    ) -> Result<Option<Match>, String> {
        self.exec_with_end(
            chars,
            start,
            start,
            None,
            None,
            self.options,
            &self.bodies,
            &[],
            0,
            news,
        )
    }

    /// Run the program from `start`, optionally requiring the match to end at `required_end`.
    #[allow(clippy::too_many_arguments)]
    fn exec_with_end(
        &self,
        chars: &[char],
        start: usize,
        first_match_pos: usize,
        required_end: Option<usize>,
        initial_caps: Option<&[u32]>,
        options: Options,
        bodies: &[(usize, Vec<Inst>)],
        calls: &[usize],
        depth: usize,
        news: &mut TheNews,
    ) -> Result<Option<Match>, String> {
        let mut scratch = MatchScratch::new();
        self.exec_with_end_scratch(
            chars,
            start,
            first_match_pos,
            required_end,
            initial_caps,
            options,
            bodies,
            calls,
            depth,
            news,
            &mut scratch,
            false,
            None,
        )
    }

    /// Run the program reusing `scratch` buffers across match start positions.
    #[allow(clippy::too_many_arguments)]
    fn exec_with_end_scratch(
        &self,
        chars: &[char],
        start: usize,
        first_match_pos: usize,
        required_end: Option<usize>,
        initial_caps: Option<&[u32]>,
        options: Options,
        bodies: &[(usize, Vec<Inst>)],
        calls: &[usize],
        depth: usize,
        news: &mut TheNews,
        scratch: &mut MatchScratch,
        reject_empty: bool,
        mut callout: Option<&mut CalloutHandler<'_>>,
    ) -> Result<Option<Match>, String> {
        if depth > THE_DEPTH_OF_THE_CALLS {
            // The official binary answers that there is no match when a
            // call goes deeper than the stack of its matcher.
            return Ok(None);
        }
        let mut caps: crate::bpath_prim::SmallBuf<u32, 12> =
            crate::bpath_prim::SmallBuf::filled(self.groups * 2, NO_CAP);
        if let Some(prev) = initial_caps {
            let n = caps.len().min(prev.len());
            caps[..n].copy_from_slice(&prev[..n]);
        }
        let stride = chars.len() + 1;
        let memo_gen = if self.can_memoize
            && !scratch.disable_memo
            && callout.is_none()
            && self
                .program
                .len()
                .checked_mul(stride)
                .is_some_and(|states| states <= 65_536)
        {
            scratch.failed.next(self.program.len() * stride)
        } else {
            0
        };
        scratch.current.clear();
        scratch.next.clear();
        crate::bpath_prim::fast_vec_push(
            &mut scratch.current,
            Thread {
                pc: 0,
                sp: start,
                caps,
                options,
                mark: None,
                mark_positions: Vec::new(),
                reset_start: None,
                loops: Vec::new(),
                calls: calls.to_vec(),
                alts: Vec::new(),
                then: TheThen::None,
                then_seq: 0,
                then_depth: 0,
                pruned: false,
                committed: false,
                seq: 0,
            },
        );
        let mut current = &mut scratch.current;
        let mut next = &mut scratch.next;
        let failed = &mut scratch.failed;
        let mut steps = 0usize;
        // The number the next thread that is made gets.
        let mut seq = 1usize;
        loop {
            while let Some(mut thread) = current.pop() {
                loop {
                    steps += 1;
                    if steps > MAX_STEPS {
                        return Err("the pattern took too long to match.".into());
                    }
                    match &self.program[thread.pc] {
                        &Inst::Char(expected) => match chars.get(thread.sp) {
                            Some(actual)
                                if *actual == expected
                                    || (thread.options.ignore_case
                                        && the_pattern_character_holds(expected, *actual)) =>
                            {
                                thread.sp += 1;
                                thread.pc += 1;
                            }
                            _ => break,
                        },
                        Inst::Any => match chars.get(thread.sp) {
                            Some(_)
                                if thread.options.dotall
                                    || !thread.options.newline.the_dot_refuses(chars, thread.sp) =>
                            {
                                thread.sp += 1;
                                thread.pc += 1;
                            }
                            _ => break,
                        },
                        Inst::Class { negated, items } => match chars.get(thread.sp) {
                            Some(actual) => {
                                let holds = if thread.options.ignore_case {
                                    class_holds_folded(items, *actual, thread.options.ucp)
                                } else {
                                    class_holds(items, *actual, thread.options.ucp)
                                };
                                if holds != *negated {
                                    thread.sp += 1;
                                    thread.pc += 1;
                                } else {
                                    break;
                                }
                            }
                            None => break,
                        },
                        &Inst::Split(first, second) => {
                            if memo_gen != 0 && !failed.mark(thread.pc * stride + thread.sp, memo_gen)
                            {
                                break;
                            }
                            let mut other = thread.clone();
                            other.pc = second;
                            other.seq = seq;
                            seq += 1;
                            // The branch that is not the preferred one waits
                            // on the stack of the threads, behind the ones
                            // that were made later: the thread that is
                            // running goes on first, and a repetition has to
                            // answer as many times as it can before the
                            // alternatives it left behind are tried.
                            crate::bpath_prim::fast_vec_push(current, other);
                            thread.pc = first;
                        }
                        &Inst::Jmp(target) => thread.pc = target,
                        &Inst::Save(slot) => {
                            if slot >= thread.caps.len() {
                                thread.caps.resize((slot | 1) + 1, NO_CAP);
                            }
                            thread.caps[slot] = thread.sp as u32;
                            thread.pc += 1;
                        }
                        Inst::AssertStart => {
                            let ok = thread.sp == 0
                                || (thread.options.multiline
                                    && thread
                                        .options
                                        .newline
                                        .a_newline_ends_at(chars, thread.sp));
                            if ok {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::AssertEnd => {
                            let newline = thread.options.newline;
                            let ok = thread.sp == chars.len()
                                || (thread.options.multiline
                                    && newline.a_newline_starts_at(chars, thread.sp))
                                || (!thread.options.dollar_endonly
                                    && newline.the_last_newline_starts_at(chars, thread.sp));
                            if ok {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        &Inst::AssertBoundary(wanted) => {
                            let before = thread.sp > 0
                                && is_word(chars[thread.sp - 1], thread.options.ucp);
                            let after = thread.sp < chars.len()
                                && is_word(chars[thread.sp], thread.options.ucp);
                            if (before != after) == wanted {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        &Inst::SetOptions(options) => {
                            thread.options = options;
                            thread.pc += 1;
                        }
                        Inst::LookAround {
                            positive,
                            behind,
                            sub,
                        } => {
                            let positive = *positive;
                            let behind = *behind;
                            // The verbs of the body of an assertion do not
                            // leave it: a `(*THEN)` that reaches the end of
                            // the body answers that the assertion does not
                            // hold, and a `(*COMMIT)` that fails ends the
                            // search when the assertion is a positive one.
                            // The official binary does not try a lookbehind
                            // whose body is wider than the text behind the
                            // place, so the verb of such a body is not met.
                            let widths = the_widths_of(&sub.program);
                            let mut inner = TheNews::default();
                            let sub_match = if !behind {
                                sub.exec_with_end(
                                    chars,
                                    thread.sp,
                                    first_match_pos,
                                    None,
                                    Some(&thread.caps),
                                    thread.options,
                                    bodies,
                                    &thread.calls,
                                    depth + 1,
                                    &mut inner,
                                )?
                            } else {
                                let mut found = None;
                                for lb_start in (0..=thread.sp).rev() {
                                    let mut attempt = TheNews::default();
                                    if let Some(m) = sub.exec_with_end(
                                        chars,
                                        lb_start,
                                        first_match_pos,
                                        Some(thread.sp),
                                        Some(&thread.caps),
                                        thread.options,
                                        bodies,
                                        &thread.calls,
                                        depth + 1,
                                        &mut attempt,
                                    )? {
                                        found = Some(m);
                                        break;
                                    }
                                    if attempt.committed
                                        && positive
                                        && the_lookbehind_is_tried(
                                            widths,
                                            thread.sp - lb_start,
                                        )
                                    {
                                        news.committed = true;
                                        return Ok(None);
                                    }
                                }
                                found
                            };
                            if inner.committed && positive && sub_match.is_none() {
                                news.committed = true;
                                return Ok(None);
                            }
                            let matched = sub_match.is_some();
                            if matched == positive {
                                if let Some(m) = sub_match {
                                    if m.mark.is_some() {
                                        thread.mark = m.mark;
                                    }
                                    // An assertion that holds leaves the
                                    // captures of its groups behind, the
                                    // way the official binary does.
                                if positive {
                                    if let Some(rs) = m.reset_start {
                                        thread.reset_start = Some(rs);
                                    }
                                    let n = thread.caps.len().min(m.caps.len());
                                    if n > 2 {
                                        for (dst, src) in
                                            thread.caps[2..n].iter_mut().zip(&m.caps[2..n])
                                        {
                                            *dst = src.map_or(NO_CAP, |v| v as u32);
                                        }
                                    }
                                }
                                }
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::Atomic { sub, group } => {
                            let group = *group;
                            let mut inner = TheNews::default();
                            if let Some(m) = sub.exec_with_end(
                                chars,
                                thread.sp,
                                first_match_pos,
                                None,
                                Some(&thread.caps),
                                thread.options,
                                bodies,
                                &thread.calls,
                                depth + 1,
                                &mut inner,
                            )? {
                                thread.sp = m.span().1;
                                let n = thread.caps.len().min(m.caps.len());
                                if n > 2 {
                                    for (dst, src) in
                                        thread.caps[2..n].iter_mut().zip(&m.caps[2..n])
                                    {
                                        *dst = src.map_or(NO_CAP, |v| v as u32);
                                    }
                                }
                                if let Some(rs) = m.reset_start {
                                    thread.reset_start = Some(rs);
                                }
                                if m.mark.is_some() {
                                    thread.mark = m.mark;
                                }
                                thread.pc += 1;
                            } else {
                                if inner.committed {
                                    news.committed = true;
                                    return Ok(None);
                                }
                                if inner.then {
                                    // The `(*THEN)` of the body leaves the
                                    // atomic group: the alternative of the
                                    // group that holds it is the next one.
                                    thread.then = TheThen::Passed(group);
                                    thread.then_seq = seq;
                                    thread.then_depth = thread.alts.len();
                                }
                                break;
                            }
                        }
                        &Inst::Backref(group) => {
                            let c_start = thread
                                .caps
                                .get(group * 2)
                                .copied()
                                .filter(|&v| v != NO_CAP)
                                .map(|v| v as usize);
                            let c_end = thread
                                .caps
                                .get(group * 2 + 1)
                                .copied()
                                .filter(|&v| v != NO_CAP)
                                .map(|v| v as usize);
                            let (Some(c_start), Some(c_end)) = (c_start, c_end) else {
                                break;
                            };
                            if c_start > c_end || c_end > chars.len() {
                                break;
                            }
                            let captured = &chars[c_start..c_end];
                            let needed = captured.len();
                            if thread.sp + needed > chars.len() {
                                break;
                            }
                            let slice = &chars[thread.sp..thread.sp + needed];
                            let ok = if thread.options.ignore_case {
                                captured
                                    .iter()
                                    .zip(slice.iter())
                                    .all(|(a, b)| *a == *b || same_case(*a, *b))
                            } else {
                                captured == slice
                            };
                            if ok {
                                thread.sp += needed;
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::BackrefNamed(_) => break,
                        Inst::Mark(name) => {
                            thread.mark = Some(name.clone());
                            if let Some(entry) =
                                thread.mark_positions.iter_mut().find(|(n, _)| n == name)
                            {
                                entry.1 = thread.sp;
                            } else {
                                thread.mark_positions.push((name.clone(), thread.sp));
                            }
                            thread.pc += 1;
                        }
                        Inst::Callout { number, name } => {
                            if let Some(cb) = callout.as_deref_mut() {
                                let mut partial_caps: Vec<Option<usize>> = thread
                                    .caps
                                    .iter()
                                    .map(|&v| (v != NO_CAP).then_some(v as usize))
                                    .collect();
                                if partial_caps.len() >= 2 {
                                    partial_caps[0] = Some(thread.reset_start.unwrap_or(start));
                                    partial_caps[1] = Some(thread.sp);
                                }
                                let partial = Match {
                                    caps: partial_caps,
                                    mark: thread.mark.clone(),
                                    reset_start: thread.reset_start,
                                };
                                match cb(&partial, *number, name.as_deref(), start)? {
                                    CalloutAction::Continue => {
                                        thread.pc += 1;
                                    }
                                    CalloutAction::Fail => {
                                        break;
                                    }
                                    CalloutAction::Abort => {
                                        news.committed = true;
                                        return Ok(None);
                                    }
                                }
                            } else {
                                thread.pc += 1;
                            }
                        }
                        Inst::ResetStart => {
                            thread.reset_start = Some(thread.sp);
                            thread.pc += 1;
                        }
                        Inst::Fail => break,
                        Inst::LoopMark => {
                            thread.loops.push(thread.sp);
                            thread.pc += 1;
                        }
                        &Inst::LoopCheck(exit) => {
                            // An iteration that took nothing ends the
                            // repetition: the official binary does not
                            // iterate again over an iteration that took
                            // nothing.
                            let began = thread.loops.pop();
                            if began == Some(thread.sp) {
                                thread.pc = exit;
                            } else {
                                thread.pc += 1;
                            }
                        }
                        Inst::Accept => {
                            if let Some(end) = required_end
                                && thread.sp != end
                            {
                                break;
                            }
                            if reject_empty
                                && thread.sp == thread.reset_start.unwrap_or(start)
                            {
                                break;
                            }
                            // The groups that are open end where the match
                            // ends.
                            let mut slot = 2;
                            while slot + 1 < thread.caps.len() {
                                if thread.caps[slot] != NO_CAP && thread.caps[slot + 1] == NO_CAP {
                                    thread.caps[slot + 1] = thread.sp as u32;
                                }
                                slot += 2;
                            }
                            if let Some(rs) = thread.reset_start {
                                thread.caps[0] = rs as u32;
                            }
                            thread.caps[1] = thread.sp as u32;
                            return Ok(Some(Match {
                                caps: thread
                                    .caps
                                    .iter()
                                    .map(|&v| (v != NO_CAP).then_some(v as usize))
                                    .collect(),
                                mark: thread.mark,
                                reset_start: thread.reset_start,
                            }));
                        }
                        Inst::Prune => {
                            // Nothing that was chosen before the verb is
                            // tried again.
                            current.clear();
                            next.clear();
                            thread.pruned = true;
                            thread.pc += 1;
                        }
                        Inst::Skip => {
                            // Like `(*PRUNE)`, and on failure advance bump-along
                            // start to the cursor where `(*SKIP)` was executed
                            // (measured on v1.1.37.02 and v2.0.33).
                            current.clear();
                            next.clear();
                            thread.pruned = true;
                            news.skip_to =
                                Some(news.skip_to.map_or(thread.sp, |prev| prev.max(thread.sp)));
                            thread.pc += 1;
                        }
                        Inst::SkipNamed(name) => {
                            if let Some(pos) = thread
                                .mark_positions
                                .iter()
                                .find(|(n, _)| n == name)
                                .map(|(_, p)| *p)
                            {
                                current.clear();
                                next.clear();
                                thread.pruned = true;
                                news.skip_to =
                                    Some(news.skip_to.map_or(pos, |prev| prev.max(pos)));
                            }
                            thread.pc += 1;
                        }
                        Inst::Commit => {
                            // Nothing that was chosen before the verb is
                            // tried again, and when nothing matches after
                            // it the search ends.
                            current.clear();
                            next.clear();
                            thread.committed = true;
                            thread.pc += 1;
                        }
                        &Inst::Alt {
                            group,
                            alt,
                            first,
                            second,
                        } => {
                            if memo_gen != 0 && !failed.mark(thread.pc * stride + thread.sp, memo_gen)
                            {
                                break;
                            }
                            // The alternative that follows waits on the
                            // stack, and the thread keeps the place it
                            // entered: a `(*THEN)` that fails goes on from
                            // there. The number is taken even when no
                            // alternative follows, so that the thread whose
                            // number is the one of this alternative is the
                            // one that follows it.
                            let mark = seq;
                            seq += 1;
                            if let Some(second) = second {
                                let mut other = thread.clone();
                                other.pc = second;
                                other.seq = mark;
                                crate::bpath_prim::fast_vec_push(current, other);
                            }
                            thread.alts.push((group, alt, mark, second.is_none()));
                            thread.pc = first;
                        }
                        &Inst::Then { group } => {
                            thread.then = TheThen::Passed(group);
                            thread.then_seq = seq;
                            thread.then_depth = thread.alts.len();
                            thread.pc += 1;
                        }
                        Inst::NewlineSeq => {
                            let width = if chars.get(thread.sp) == Some(&'\r')
                                && chars.get(thread.sp + 1) == Some(&'\n')
                            {
                                Some(2)
                            } else {
                                match chars.get(thread.sp) {
                                    Some(character)
                                        if if thread.options.bsr_anycrlf {
                                            *character == '\r' || *character == '\n'
                                        } else {
                                            THE_NEWLINES_OF_ANY.contains(character)
                                        } =>
                                    {
                                        Some(1)
                                    }
                                    _ => None,
                                }
                            };
                            match width {
                                Some(width) => {
                                    thread.sp += width;
                                    thread.pc += 1;
                                }
                                None => break,
                            }
                        }
                        Inst::AssertStartOfSubject => {
                            if thread.sp == 0 {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::AssertEndOfText => {
                            if thread.sp == chars.len() {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::AssertEndOrFinalNewline => {
                            let ok = thread.sp == chars.len()
                                || thread
                                    .options
                                    .newline
                                    .the_last_newline_starts_at(chars, thread.sp);
                            if ok {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        Inst::AssertFirstMatchPos => {
                            if thread.sp == first_match_pos {
                                thread.pc += 1;
                            } else {
                                break;
                            }
                        }
                        &Inst::Call(group) => {
                            let Some((_, body)) =
                                bodies.iter().find(|(number, _)| *number == group)
                            else {
                                break;
                            };
                            let mut program = vec![Inst::Save(0)];
                            program.extend(shift_block(body, 1));
                            program.push(Inst::Save(1));
                            program.push(Inst::Match);
                            let mut deeper = thread.calls.clone();
                            deeper.push(group);
                            let can_memoize = program_is_memoizable(&program);
                            let sub = Regex {
                                program,
                                groups: self.groups,
                                names: Vec::new(),
                                options: thread.options,
                                bodies: Vec::new(),
                                first_char: None,
                                no_start_opt: false,
                                required_end_alts: None,
                                callouts: Vec::new(),
                                can_memoize,
                            };
                            // A call does not give the captures of the
                            // group it calls to the pattern: the answer of
                            // the call is only where it ends.
                            let mut inner = TheNews::default();
                            match sub.exec_with_end(
                                chars,
                                thread.sp,
                                first_match_pos,
                                None,
                                Some(&thread.caps),
                                thread.options,
                                bodies,
                                &deeper,
                                depth + 1,
                                &mut inner,
                            )? {
                                Some(found) => {
                                    thread.sp = found.span().1;
                                    thread.pc += 1;
                                }
                                None => {
                                    // A `(*THEN)` does not leave a call,
                                    // and a `(*COMMIT)` that fails ends the
                                    // search.
                                    if inner.committed {
                                        news.committed = true;
                                        return Ok(None);
                                    }
                                    break;
                                }
                            }
                        }
                        Inst::CallNamed(_) => break,
                        Inst::BranchOn { condition, yes, no } => {
                            let holds = match condition {
                                Condition::Group(group) => {
                                    thread.caps.get(group * 2).is_some_and(|&v| v != NO_CAP)
                                }
                                Condition::Recursion(None) => !thread.calls.is_empty(),
                                Condition::Recursion(Some(group)) => {
                                    thread.calls.contains(group)
                                }
                            };
                            thread.pc = if holds { *yes } else { *no };
                        }
                        Inst::BranchOnNamed { .. } => break,
                        Inst::BranchOnLook {
                            positive,
                            behind,
                            sub,
                            yes,
                            no,
                        } => {
                            let positive = *positive;
                            let behind = *behind;
                            let yes = *yes;
                            let no = *no;
                            // The verbs of the assertion of a condition do
                            // not leave it: a `(*THEN)` that reaches the
                            // end of it answers that the condition does not
                            // hold, and a `(*COMMIT)` that fails ends the
                            // search when the condition is a positive one.
                            let widths = the_widths_of(&sub.program);
                            let mut inner = TheNews::default();
                            let found = if !behind {
                                sub.exec_with_end(
                                    chars,
                                    thread.sp,
                                    first_match_pos,
                                    None,
                                    Some(&thread.caps),
                                    thread.options,
                                    bodies,
                                    &thread.calls,
                                    depth + 1,
                                    &mut inner,
                                )?
                            } else {
                                let mut found = None;
                                for lb_start in (0..=thread.sp).rev() {
                                    let mut attempt = TheNews::default();
                                    if let Some(m) = sub.exec_with_end(
                                        chars,
                                        lb_start,
                                        first_match_pos,
                                        Some(thread.sp),
                                        Some(&thread.caps),
                                        thread.options,
                                        bodies,
                                        &thread.calls,
                                        depth + 1,
                                        &mut attempt,
                                    )? {
                                        found = Some(m);
                                        break;
                                    }
                                    if attempt.committed
                                        && positive
                                        && the_lookbehind_is_tried(
                                            widths,
                                            thread.sp - lb_start,
                                        )
                                    {
                                        news.committed = true;
                                        return Ok(None);
                                    }
                                }
                                found
                            };
                            if inner.committed && positive && found.is_none() {
                                news.committed = true;
                                return Ok(None);
                            }
                            let holds = found.is_some() == positive;
                            if holds
                                && positive
                                && let Some(m) = found
                            {
                                let n = thread.caps.len().min(m.caps.len());
                                if n > 2 {
                                    for (dst, src) in
                                        thread.caps[2..n].iter_mut().zip(&m.caps[2..n])
                                    {
                                        *dst = src.map_or(NO_CAP, |v| v as u32);
                                    }
                                }
                            }
                            thread.pc = if holds { yes } else { no };
                        }
                        Inst::Match => {
                            if let Some(end) = required_end
                                && thread.sp != end {
                                    break;
                                }
                            if reject_empty
                                && thread.sp == thread.reset_start.unwrap_or(start)
                            {
                                break;
                            }
                            if let Some(rs) = thread.reset_start {
                                thread.caps[0] = rs as u32;
                            }
                            return Ok(Some(Match {
                                caps: thread
                                    .caps
                                    .iter()
                                    .map(|&v| (v != NO_CAP).then_some(v as usize))
                                    .collect(),
                                mark: thread.mark,
                                reset_start: thread.reset_start,
                            }));
                        }
                    }
                }
                // The thread died. A `(*THEN)` that fails goes on with the
                // alternative of the group that holds it, and a
                // `(*COMMIT)` that fails is remembered: what comes after
                // the verb may still match, so the search ends only when no
                // thread is left.
                if thread.committed {
                    news.committed = true;
                }
                if let TheThen::Passed(group) = thread.then {
                    if thread.pruned {
                        // A `(*PRUNE)` that was passed before the verb
                        // answers what it answers without one.
                        current.clear();
                    } else if current
                        .iter()
                        .any(|other| other.then == thread.then && other.seq >= thread.then_seq)
                    {
                        // What follows the verb is still to be tried: the
                        // death of this thread is a plain step back inside
                        // it, and the verb has not answered yet.
                    } else {
                        // The official binary goes on with the alternative
                        // that follows the one the verb sits in, of the
                        // innermost group with alternatives that was
                        // entered after the verb or that holds it.
                        let mark = if thread.alts.len() > thread.then_depth {
                            thread.alts.last().map(|(_, _, mark, _)| *mark)
                        } else {
                            group.and_then(|group| {
                                thread
                                    .alts
                                    .iter()
                                    .rfind(|(open, ..)| *open == group)
                                    .map(|(_, _, mark, _)| *mark)
                            })
                        };
                        match mark {
                            Some(mark) => current.retain(|other| other.seq <= mark),
                            None if depth == 0 => {
                                // No group with alternatives holds the verb:
                                // the official binary answers what a
                                // `(*PRUNE)` answers.
                                current.clear();
                            }
                            None => {
                                // The verb leaves the pattern: the one that
                                // asked for it answers.
                                news.then = true;
                                return Ok(None);
                            }
                        }
                    }
                }
            }
            if next.is_empty() {
                return Ok(None);
            }
            mem::swap(&mut current, &mut next);
            next.clear();
        }
    }
}

/// A match of a pattern.
#[derive(Debug, Clone)]
pub struct Match {
    caps: Vec<Option<usize>>,
    mark: Option<String>,
    reset_start: Option<usize>,
}

impl Match {
    /// The name of the most recent `(*MARK:NAME)` / `(*:NAME)` passed on the
    /// winning match path, if any.
    pub fn mark(&self) -> Option<&str> {
        self.mark.as_deref()
    }
    /// Where the whole match starts and ends, counting from zero.
    pub fn span(&self) -> (usize, usize) {
        (self.caps[0].unwrap_or(0), self.caps[1].unwrap_or(0))
    }

    /// Where one group starts and ends, counting from zero.
    ///
    /// `None` means the group took no part in the match: the alternative
    /// that holds it did not run, or the optional group was not there.
    pub fn span_of(&self, group: usize) -> Option<(usize, usize)> {
        let start = (*self.caps.get(group * 2)?)?;
        let end = (*self.caps.get(group * 2 + 1)?)?;
        Some((start, end))
    }

    /// The text of the whole match.
    pub fn text(&self, chars: &[char]) -> String {
        let (start, end) = self.span();
        chars[start.min(chars.len())..end.min(chars.len())]
            .iter()
            .collect()
    }

    /// The text of one group, when the group took part in the match.
    pub fn group(&self, index: usize, chars: &[char]) -> Option<String> {
        let (start, end) = self.span_of(index)?;
        if start <= end && end <= chars.len() {
            Some(chars[start..end].iter().collect())
        } else {
            None
        }
    }
}

/// Whether a character is in a class.
fn class_holds(items: &[ClassItem], character: char, ucp: bool) -> bool {
    items.iter().any(|item| match item {
        ClassItem::Single(expected) => *expected == character,
        ClassItem::Range(low, high) => character >= *low && character <= *high,
        ClassItem::Named(named) => named.holds(character, ucp),
        ClassItem::NotNamed(named) => !named.holds(character, ucp),
        ClassItem::Property { name, negated } => {
            let holds = unicode::the_ranges_of(name)
                .map(|ranges| {
                    ranges
                        .binary_search_by(|(first, last)| {
                            let code = character as u32;
                            if *last < code {
                                core::cmp::Ordering::Less
                            } else if *first > code {
                                core::cmp::Ordering::Greater
                            } else {
                                core::cmp::Ordering::Equal
                            }
                        })
                        .is_ok()
                })
                .unwrap_or(false);
            holds != *negated
        }
    })
}

/// The options of a pattern, and the pattern without them.
///
/// AutoHotkey spells options ahead of the pattern with a closing parenthesis
/// (`i)abc`, `im)^foo`, `is)a.*b`, `O)foo`, `P)foo`, `` `a)foo ``), and PCRE
/// also allows leading inline flag groups such as `(?i)` or `(?im)`.
/// The options that AutoHotkey spells ahead of the pattern with a closing
/// parenthesis (`i)abc`, `im)^foo`, `is)a.*b`, `O)foo`, `P)foo`), and the
/// pattern that PCRE is handed.
///
/// The official binary strips the options before it compiles, so the
/// offsets of the compile errors count from the pattern without them.
fn split_the_ahk_options_with_newline(
    pattern: &str,
    default_newline: Newline,
    allow_v1_options: bool,
) -> (&str, Options) {
    let mut options = Options {
        newline: default_newline,
        ..Options::default()
    };
    let mut rest = pattern;

    // AutoHotkey leading `options)pattern`: look for the first `)` before any `(`.
    if let Some(close) = rest.find(')') {
        let prefix = &rest[..close];
        if !prefix.contains('(') && is_ahk_option_prefix(prefix, allow_v1_options) {
            apply_the_ahk_options(prefix, &mut options);
            rest = &rest[close + 1..];
        }
    }

    (rest, options)
}

/// The leading inline flags of PCRE (`(?i)abc`, `(?im)abc`), and the
/// pattern without them.
///
/// These flags are a part of the pattern that the official binary hands to
/// PCRE, so they stay in the pattern that is checked: only the pattern
/// that the engine compiles loses them.
fn strip_the_inline_flags(pattern: &str, mut options: Options) -> (String, Options) {
    let mut rest = pattern;

    // Inline leading PCRE flags such as `(?i)` or `(?im)` (must not be `(?:...)`).
    while let Some(after) = rest.strip_prefix("(?") {
        let Some(close) = after.find(')') else {
            break;
        };
        let flags = &after[..close];
        if !flags.is_empty()
            && flags
                .chars()
                .all(|c| matches!(c, 'i' | 'm' | 's' | 'U' | 'x' | 'D' | 'A' | 'J' | 'X' | 'S' | 'C' | '-'))
        {
            apply_option_flags(flags, &mut options);
            rest = &after[close + 1..];
        } else {
            break;
        }
    }

    (rest.to_string(), options)
}

/// Whether `prefix` contains only valid AutoHotkey regex option characters.
fn is_ahk_option_prefix(prefix: &str, allow_v1_options: bool) -> bool {
    let mut chars = prefix.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | 'i' | 'm' | 's' | 'x' | 'A' | 'D' | 'J' | 'U' | 'X'
            | 'S' | 'C' | '\n' | '\r' | '\x07' => {}
            'O' | 'P' if allow_v1_options => {}
            '`' => match chars.next() {
                Some('n' | 'r' | 'a') => {}
                _ => return false,
            },
            _ => return false,
        }
    }
    true
}

/// The options ahead of the pattern, the way the official binary reads them.
///
/// Read in `get_compiled_regex` of `source/script2.cpp`: the letters `i`, `m`,
/// `s`, `x`, `A`, `D`, `J`, `U`, `X`, `C`, `O`, `P` and `S` are the options,
/// the spaces and the tabs are fillers, and the control characters of the
/// newline -- the pair `\r\n`, the `\r`, the `\n` and the alert `\a` -- are the
/// convention of the newlines. A letter that is not one of them turns the
/// whole pattern into a pattern without options; it is not a negation of the
/// flags the way the inline flags of PCRE read a `-`.
fn apply_the_ahk_options(prefix: &str, options: &mut Options) {
    let characters: Vec<char> = prefix.chars().collect();
    let mut at = 0usize;
    while at < characters.len() {
        match characters[at] {
            '\r' => {
                if characters.get(at + 1) == Some(&'\n') {
                    options.newline = Newline::CrLf;
                    at += 2;
                    continue;
                }
                options.newline = Newline::Cr;
            }
            '\n' => options.newline = Newline::Lf,
            '\x07' => options.newline = Newline::Any,
            '`' => {
                match characters.get(at + 1) {
                    Some('n') => options.newline = Newline::Lf,
                    Some('r') => options.newline = Newline::Cr,
                    Some('a') => options.newline = Newline::Any,
                    _ => {}
                }
                at += 1;
            }
            other => {
                let mut buffer = [0u8; 4];
                apply_option_flags(other.encode_utf8(&mut buffer), options);
            }
        }
        at += 1;
    }
}

/// Apply option flags (with optional `-` negation) to `options`.
fn apply_option_flags(flags: &str, options: &mut Options) {
    let mut negated = false;
    let mut chars = flags.chars();
    while let Some(c) = chars.next() {
        match c {
            '-' => negated = true,
            ' ' | '\t' | '\n' | '\r' | '\x07' => {}
            '`' => match chars.next() {
                Some('n') => options.newline = Newline::Lf,
                Some('r') => options.newline = Newline::Cr,
                Some('a') => options.newline = Newline::Any,
                _ => {}
            },
            'i' => options.ignore_case = !negated,
            // Measured on the binary of v1.1.37.02: the `m` of AutoHotkey
            // is the `PCRE_MULTILINE` of the convention of the pattern, and
            // it does not change the convention itself -- the `m)^b` of the
            // `a\r\nb` is the `b` and the one of the `a\nb` is nothing, and
            // so the `^` of a pattern of one line reads the pair that ends a
            // newline.
            'm' => options.multiline = !negated,
            's' => options.dotall = !negated,
            'U' => options.ungreedy = !negated,
            'A' => options.anchored = !negated,
            'D' => options.dollar_endonly = !negated,
            'x' => options.extended = !negated,
            // Measured on the binary of v1.1.37.02: the last of the two letters
            // governs -- `OP)` is the mode of the places and `PO)` is the mode
            // of the object -- so the letter that is read last turns the other
            // one off.
            'O' => {
                options.object_mode = !negated;
                if !negated {
                    options.position_mode = false;
                }
            }
            'P' => {
                options.position_mode = !negated;
                if !negated {
                    options.object_mode = false;
                }
            }
            'J' => options.dupnames = !negated,
            'C' => options.auto_callout = !negated,
            'X' | 'S' => {}
            _ => {}
        }
    }
}

/// Whether two characters are the same, whatever the case, for the
/// comparison of a back reference.
///
/// The fold of it is the one of the ASCII: measured on the binary of
/// v1.1.37.02, the `i)(a)\1` of `aA` finds the text, and the fold outside
/// the ASCII is not measured for the back reference.
fn same_case(one: char, other: char) -> bool {
    one.eq_ignore_ascii_case(&other)
}

/// Whether a character of the text is the one of the pattern, when the
/// pattern is caseless.
///
/// Measured on the binary of v1.1.37.02 and on the one of the v2.0.33: the
/// pattern is the side that folds, and the fold is the other case of the
/// character of the pattern. The `i)` of the U+212A folds to the `k` and
/// finds it, and the `i)k` does not find the U+212A; the `i)` of the U+1C5
/// folds to the U+1C4 and finds it, and the `i)` of the U+00DF does not
/// fold to the U+1E9E.
fn the_pattern_character_holds(expected: char, actual: char) -> bool {
    actual == expected || unicode::the_other_case(expected) == Some(actual)
}

/// Whether a character of the tree stands for an unpaired high surrogate.
///
/// Measured on the binary of v1.1.37.02: the atom of the pattern that is an
/// unpaired high surrogate never matches -- `RegExMatch("a", Chr(0xD83D))` is
/// zero and so is `RegExMatch(Chr(0xD83D), Chr(0xD83D))` -- while the
/// alternatives and the quantifiers around it still match, the way an atom
/// that fails does: `Chr(0xD83D) . "|a"` finds the `a`, and
/// `Chr(0xD83D) . "+"` finds nothing. A pair of surrogates is one character
/// and is read as the character itself before the pattern is compiled.
fn is_a_high_surrogate_stand_in(character: char) -> bool {
    crate::text16::the_surrogate_of_a_character(character)
        .is_some_and(|unit| (0xD800..=0xDBFF).contains(&unit))
}

/// Whether a character of the tree stands for a low surrogate.
fn is_a_low_surrogate_stand_in(character: char) -> bool {
    crate::text16::the_surrogate_of_a_character(character)
        .is_some_and(|unit| (0xDC00..=0xDFFF).contains(&unit))
}

/// Whether a class holds a character, whatever the case.
///
/// The members of the class are the side that folds, the way the character
/// of the pattern is: measured on the binary of v1.1.37.02, the
/// `i)[` U+00E9 `]` holds the U+00C9 and the `i)[k]` does not hold the
/// U+212A. The classes of the tables have no case of their own, so the
/// `[:lower:]` of a caseless pattern is read with the case of the character
/// folded, the way it was before the fold outside the ASCII was carried.
fn class_holds_folded(items: &[ClassItem], character: char, ucp: bool) -> bool {
    if class_holds(items, character, ucp) {
        return true;
    }
    if items.iter().any(|item| an_item_folds_to(item, character)) {
        return true;
    }
    class_holds(items, character.to_ascii_lowercase(), ucp)
        || class_holds(items, character.to_ascii_uppercase(), ucp)
}

/// Whether the other case of a member of a class is the character.
///
/// A range folds every character of it, which is what the compiler of PCRE
/// writes into the class of a caseless pattern.
fn an_item_folds_to(item: &ClassItem, character: char) -> bool {
    match item {
        ClassItem::Single(expected) => unicode::the_other_case(*expected) == Some(character),
        ClassItem::Range(low, high) => {
            (*low..=*high).any(|one| unicode::the_other_case(one) == Some(character))
        }
        ClassItem::Named(_) | ClassItem::NotNamed(_) | ClassItem::Property { .. } => false,
    }
}

/// Whether a character is one of the letters, the digits or the
/// underscore.
///
/// Measured on the binary of v1.1.37.02: the boundaries are asked of the
/// word characters of the ASCII, so a boundary sits between a letter of the
/// ASCII and a letter that is not one of the ASCII. The `(*UCP)` asks them
/// of the word characters of the Unicode: measured, the `(*UCP)\b` of the
/// U+00E9 alone holds and the `\b` of it does not.
fn is_word(character: char, ucp: bool) -> bool {
    if ucp {
        return unicode::is_a_word(character);
    }
    character.is_ascii_alphanumeric() || character == '_'
}

/// The condition of a conditional group, the way the pattern spells it.
enum TheCondition {
    /// `(?(DEFINE)...)`: the groups are there to be called.
    Define,
    /// `(?(1)...)`: the group took part in the match.
    Group(usize),
    /// `(?(name)...)`: the group that is named took part in the match.
    Named(String),
    /// `(?(+1)...)` and `(?(-1)...)`: the sign and the number.
    Relative(i64, i64),
    /// `(?(?=...)...)`: the assertion holds.
    Look {
        positive: bool,
        behind: bool,
        sub: Box<Regex>,
    },
    /// `(?(R)...)`, `(?(R1)...)` and `(?(R0)...)`.
    Recursion(Option<usize>),
}

/// What the compiler of PCRE knows about the first character of a branch.
///
/// `Unset` is not the same as `None`: a group takes the first character of
/// its body only when nothing was met before it, and a repetition that may
/// be taken zero times takes back what was known before the atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// Nothing was met yet.
    Unset,
    /// Something was met that does not say what the first character is.
    None,
    /// The first character, and whether the case of it is not taken into
    /// account.
    Is(char, bool),
}

impl First {
    /// What a branch that follows makes of the first character of the
    /// branches before it.
    ///
    /// The official binary keeps the first character of the first branch
    /// only when every branch that follows starts with the same one.
    fn with_the_branch(self, branch: First) -> First {
        match self {
            First::Is(..) if self != branch => First::None,
            _ => self,
        }
    }
}

/// What an atom of a pattern asks of the first character of the branch it
/// is in.
#[derive(Debug, Clone, Copy)]
enum TheItem {
    /// The atom says nothing: a verb, an anchor, a boundary, an assertion, a
    /// comment.
    Silent,
    /// The atom takes a character that may be any one.
    Any,
    /// The atom takes this character.
    Character(char),
    /// The atom takes a character that is not known, and does not say what a
    /// repetition of zero takes back to: a back reference, a call and
    /// `(*ACCEPT)`.
    Unknown,
    /// The atom is the `^` of a pattern.
    Circumflex,
    /// The atom is a group whose first character is this one.
    Group(First),
}

/// What a class asks of the first character of the branch it is in.
///
/// The official binary turns a class that holds one character into the
/// character itself, and a class that holds every character but one into
/// the one it does not hold, which says nothing about the first character.
fn the_item_of_the_class(negated: bool, items: &[ClassItem]) -> TheItem {
    if negated {
        return TheItem::Any;
    }
    match items {
        [ClassItem::Single(character)] => TheItem::Character(*character),
        [ClassItem::Range(low, high)] if low == high => TheItem::Character(*low),
        _ => TheItem::Any,
    }
}

/// Maximum parenthesized/conditional group nesting depth allowed during compilation.
const MAX_GROUP_NESTING: usize = 80;

/// The compiler of a pattern.
struct Compiler<'a> {
    /// The pattern, one character per entry.
    chars: &'a [char],
    /// Where the compiler is.
    index: usize,
    /// The program so far.
    program: Vec<Inst>,
    groups: usize,
    /// The name of each group, by the number of it.
    names: Vec<Option<String>>,
    /// Active matching options (`i`, `m`, `s`, `U`).
    options: Options,
    /// The body of each capturing group that was compiled, for the calls.
    bodies: Vec<(usize, Vec<Inst>)>,
    /// The number the next group with more than one alternative gets.
    next_group: usize,
    no_start_opt: bool,
    /// Whether the pattern asks for `(*UCP)`.
    ucp: bool,
    /// Current parenthesized group nesting depth.
    depth: usize,
    /// What the branch knows about its first character, the way the compiler
    /// of PCRE keeps it.
    first: First,
    /// What the first character falls back to when a repetition that may be
    /// taken zero times follows the atom.
    zero_first: First,
    /// What the group that `atom` compiled last asks of the first character
    /// of the branch.
    the_item: Option<TheItem>,
    /// Callout syntax policy for `(?C...)`.
    callout_syntax: CalloutSyntax,
    /// Callouts collected during compilation.
    callouts: Vec<CalloutSpec>,
}

impl<'a> Compiler<'a> {
    /// A compiler over a pattern.
    fn new(
        chars: &'a [char],
        index: usize,
        groups: usize,
        names: Vec<Option<String>>,
        options: Options,
        bodies: Vec<(usize, Vec<Inst>)>,
        depth: usize,
    ) -> Self {
        Self {
            chars,
            index,
            program: Vec::new(),
            groups,
            names,
            options,
            bodies,
            next_group: 0,
            no_start_opt: false,
            ucp: false,
            depth,
            first: First::Unset,
            zero_first: First::Unset,
            the_item: None,
            callout_syntax: CalloutSyntax::PcreOnly,
            callouts: Vec::new(),
        }
    }
}

impl<'a> Compiler<'a> {
    /// Take note of what an atom asks of the first character of the branch.
    ///
    /// The rules are the ones of the compiler of PCRE: a group takes the
    /// first character of its body only when nothing was met before it, and
    /// locks it; an atom that takes any character ends a first character
    /// that was not set yet; a back reference, a call and `(*ACCEPT)` end it
    /// without saying what a repetition of zero takes back to.
    fn note_the_item(&mut self, item: TheItem) {
        match item {
            TheItem::Silent => {}
            TheItem::Circumflex => {
                if self.options.multiline && self.first == First::Unset {
                    self.first = First::None;
                }
            }
            TheItem::Any => {
                if self.first == First::Unset {
                    self.first = First::None;
                }
                self.zero_first = self.first;
            }
            TheItem::Unknown => {
                if self.first == First::Unset {
                    self.first = First::None;
                }
            }
            TheItem::Character(character) => {
                if self.first == First::Unset {
                    self.zero_first = First::None;
                    self.first = if self.options.ignore_case && !character.is_ascii() {
                        // The official binary takes the other case of a
                        // character out of the tables of the Unicode, and
                        // the engine folds the case of the ASCII alone, so
                        // the places that the official binary tries are not
                        // known here.
                        First::None
                    } else {
                        First::Is(character, self.options.ignore_case)
                    };
                } else {
                    self.zero_first = self.first;
                }
            }
            TheItem::Group(sub) => {
                self.zero_first = self.first;
                if self.first == First::Unset {
                    self.first = if matches!(sub, First::Is(..)) {
                        sub
                    } else {
                        First::None
                    };
                    self.zero_first = First::None;
                }
            }
        }
    }

    /// Take note of what the block of an atom that is not a group asks of
    /// the first character of the branch.
    fn note_the_block(&mut self, block: &[Inst]) {
        for instruction in block {
            let item = match instruction {
                Inst::Char(character) => TheItem::Character(*character),
                Inst::Any | Inst::NewlineSeq => TheItem::Any,
                Inst::Class { negated, items } => the_item_of_the_class(*negated, items),
                Inst::Backref(_)
                | Inst::BackrefNamed(_)
                | Inst::Call(_)
                | Inst::CallNamed(_)
                | Inst::Accept => TheItem::Unknown,
                Inst::AssertStart => TheItem::Circumflex,
                Inst::AssertEnd
                | Inst::AssertStartOfSubject
                | Inst::AssertEndOfText
                | Inst::AssertEndOrFinalNewline
                | Inst::AssertFirstMatchPos
                | Inst::AssertBoundary(_)
                | Inst::LookAround { .. }
                | Inst::Mark(_)
                | Inst::Callout { .. }
                | Inst::ResetStart
                | Inst::Prune
                | Inst::Skip
                | Inst::SkipNamed(_)
                | Inst::Commit
                | Inst::Then { .. }
                | Inst::Fail
                | Inst::SetOptions(_) => TheItem::Silent,
                // A shape that the engine builds out of several items: nothing
                // is known about the first character.
                _ => TheItem::Any,
            };
            self.note_the_item(item);
        }
    }

    /// The character that comes next.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    /// The character that comes after the one that comes next.
    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    /// Compile the whole pattern.
    fn compile(&mut self) -> Result<(), String> {
        self.alternation()?;
        if self.options.auto_callout {
            self.program.push(Inst::Callout {
                number: 255,
                name: None,
            });
            self.no_start_opt = true;
        }
        if self.index < self.chars.len() {
            return Err(format!(
                "the pattern has {:?} left over",
                self.chars[self.index]
            ));
        }
        Ok(())
    }

    /// `branch ('|' branch)*`
    ///
    /// The branches are compiled one by one and put together afterwards:
    /// the layout of an alternation is the one of a choice, and it is
    /// easier to lay out than to write.
    fn alternation(&mut self) -> Result<(), String> {
        self.alternation_with_reset(false)
    }

    /// `branch ('|' branch)*`, optionally resetting capture group numbers for
    /// each branch (`(?|...)`).
    fn alternation_with_reset(&mut self, branch_reset: bool) -> Result<(), String> {
        const MAX_PARSE_DEPTH: usize = 128;
        if self.depth >= MAX_PARSE_DEPTH {
            return Err("the pattern nests too many groups.".into());
        }
        let (branches, first) = self.the_branches_with_reset(branch_reset)?;
        self.first = first;
        let assembled = assemble(branches, &mut self.next_group);
        let base = self.program.len();
        if base.saturating_add(assembled.len()) > MAX_QUANTIFY_INST {
            return Err("regular expression is too large.".into());
        }
        self.program.extend(shift_block(&assembled, base));
        Ok(())
    }

    /// The branches of an alternation, one by one.
    ///
    /// A conditional group lays its two branches out itself, so it asks for
    /// the branches instead of the alternation that is put together.
    fn the_branches(&mut self) -> Result<(Vec<Vec<Inst>>, First), String> {
        self.the_branches_with_reset(false)
    }

    fn the_branches_with_reset(
        &mut self,
        branch_reset: bool,
    ) -> Result<(Vec<Vec<Inst>>, First), String> {
        let mut branches: Vec<Vec<Inst>> = Vec::new();
        let mut first = First::Unset;
        let mut is_the_first_branch = true;
        let start_groups = self.groups;
        let mut max_groups = self.groups;
        loop {
            let names = core::mem::take(&mut self.names);
            let bodies = core::mem::take(&mut self.bodies);
            let branch_start_groups = if branch_reset {
                start_groups
            } else {
                self.groups
            };
            let mut branch = Compiler::new(
                self.chars,
                self.index,
                branch_start_groups,
                names,
                self.options,
                bodies,
                self.depth,
            );
            branch.next_group = self.next_group;
            branch.no_start_opt = self.no_start_opt;
            branch.ucp = self.ucp;
            branch.callout_syntax = self.callout_syntax;
            let res = branch.concat();
            self.names = branch.names;
            self.bodies = branch.bodies;
            self.callouts.extend(branch.callouts);
            res?;
            first = if is_the_first_branch {
                branch.first
            } else {
                first.with_the_branch(branch.first)
            };
            is_the_first_branch = false;
            branches.push(branch.program);
            self.index = branch.index;
            max_groups = max_groups.max(branch.groups);
            if !branch_reset {
                self.groups = branch.groups;
            }
            self.next_group = branch.next_group;
            self.no_start_opt |= branch.no_start_opt;
            self.ucp |= branch.ucp;
            if self.peek() == Some('|') {
                self.index += 1;
                continue;
            }
            break;
        }
        if branch_reset {
            self.groups = max_groups;
        }
        Ok((branches, first))
    }

    /// Skip unescaped ASCII whitespace and `#` comments when `x` (extended) mode is active.
    fn skip_extended_trivia(&mut self) {
        while let Some(c) = self.peek() {
            if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c') {
                self.index += 1;
            } else if c == '#' {
                // Respect active newline convention (measured live on v1.1.37.02
                // default CRLF vs v2.0.33 LF/AnyCrLf).
                let mut prev = '\0';
                while let Some(ch) = self.peek() {
                    self.index += 1;
                    let ended = match self.options.newline {
                        Newline::CrLf => prev == '\r' && ch == '\n',
                        Newline::Cr => ch == '\r',
                        _ => ch == '\n',
                    };
                    if ended {
                        break;
                    }
                    prev = ch;
                }
            } else {
                break;
            }
        }
    }

    /// The pieces of a branch, until the bar or the closing parenthesis.
    fn concat(&mut self) -> Result<(), String> {
        while let Some(character) = self.peek() {
            if self.options.extended {
                self.skip_extended_trivia();
                match self.peek() {
                    None | Some('|') | Some(')') => break,
                    _ => {}
                }
            } else if character == '|' || character == ')' {
                break;
            }
            if self.options.auto_callout {
                self.program.push(Inst::Callout {
                    number: 255,
                    name: None,
                });
            }
            self.repeat()?;
        }
        Ok(())
    }

    /// An atom and the repetition that may follow it.
    fn repeat(&mut self) -> Result<(), String> {
        let mut atom = self.atom()?;
        match self.the_item.take() {
            Some(item) => self.note_the_item(item),
            None => self.note_the_block(&atom),
        }
        loop {
            if self.options.extended {
                self.skip_extended_trivia();
            }
            let (low, high) = match self.peek() {
                Some('*') => {
                    self.index += 1;
                    (0, None)
                }
                Some('+') => {
                    self.index += 1;
                    (1, None)
                }
                Some('?') => {
                    self.index += 1;
                    (0, Some(1))
                }
                Some('{') => match self.counted()? {
                    Some(counts) => counts,
                    None => break,
                },
                _ => break,
            };
            if low == 0 {
                // A repetition that may be taken zero times takes back what
                // the first character was before the atom.
                self.first = self.zero_first;
            }
            let possessive = if self.peek() == Some('+') {
                self.index += 1;
                true
            } else {
                false
            };
            if possessive {
                let quantified = quantify(&atom, low, high, true)?;
                let sub_groups = self.groups + 1;
                let mut sub_prog = vec![Inst::Save(0)];
                sub_prog.extend(shift_block(&quantified, 1));
                sub_prog.push(Inst::Save(1));
                sub_prog.push(Inst::Match);
                let can_memoize = program_is_memoizable(&sub_prog);
                let sub = Regex {
                    program: sub_prog,
                    groups: sub_groups,
                    names: self.names.clone(),
                    options: self.options,
                    bodies: Vec::new(),
                    first_char: None,
                    no_start_opt: false,
                    required_end_alts: None,
                    callouts: Vec::new(),
                    can_memoize,
                };
                atom = vec![Inst::Atomic {
                    sub: Box::new(sub),
                    group: None,
                }];
            } else {
                let mut greedy = if self.peek() == Some('?') {
                    self.index += 1;
                    false
                } else {
                    true
                };
                if self.options.ungreedy {
                    greedy = !greedy;
                }
                atom = quantify(&atom, low, high, greedy)?;
            }
        }
        // The block goes in at the end of the program, so the jumps
        // inside it move with it.
        let base = self.program.len();
        if base.saturating_add(atom.len()) > MAX_QUANTIFY_INST {
            return Err("regular expression is too large.".into());
        }
        self.program.extend(shift_block(&atom, base));
        Ok(())
    }

    /// The counts of a `{n}`, a `{n,}` or a `{n,m}`.
    ///
    /// A brace that does not hold a count is a literal brace, the way
    /// PCRE reads it.
    fn counted(&mut self) -> Result<Option<(u32, Option<u32>)>, String> {
        let start = self.index;
        self.index += 1;
        let mut low = String::new();
        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                low.push(character);
                self.index += 1;
                continue;
            }
            break;
        }
        if low.is_empty() {
            self.index = start;
            return Ok(None);
        }
        let low: u32 = low
            .parse()
            .map_err(|_| "the count of a repetition is too large.".to_string())?;
        match self.peek() {
            Some('}') => {
                self.index += 1;
                Ok(Some((low, Some(low))))
            }
            Some(',') => {
                self.index += 1;
                let mut high = String::new();
                while let Some(character) = self.peek() {
                    if character.is_ascii_digit() {
                        high.push(character);
                        self.index += 1;
                        continue;
                    }
                    break;
                }
                if self.peek() != Some('}') {
                    // A brace that does not close is not a count: it is a
                    // literal brace, the way the official binary reads it.
                    self.index = start;
                    return Ok(None);
                }
                self.index += 1;
                if high.is_empty() {
                    Ok(Some((low, None)))
                } else {
                    let high: u32 = high
                        .parse()
                        .map_err(|_| "the count of a repetition is too large.".to_string())?;
                    if high < low {
                        return Err("the counts of a repetition are the wrong way round.".into());
                    }
                    Ok(Some((low, Some(high))))
                }
            }
            _ => {
                self.index = start;
                Ok(None)
            }
        }
    }

    /// One atom of a pattern.
    fn atom(&mut self) -> Result<Vec<Inst>, String> {
        let Some(character) = self.peek() else {
            return Ok(Vec::new());
        };
        self.index += 1;
        match character {
            '(' => {
                // The groups that do not capture are carried, because the
                // groups that do not capture are the ones a pattern
                // usually has. A group may be named, and PCRE spells the
                // name in three ways: `(?<name>`, `(?'name'` and
                // `(?P<name>`.
                let mut capturing = true;
                let mut name: Option<String> = None;
                let mut lookaround: Option<(bool, bool)> = None;
                let mut atomic = false;
                let mut branch_reset = false;
                let mut scoped_options: Option<Options> = None;
                if self.peek() == Some('*') {
                    // PCRE backtracking control verb: `(*MARK:NAME)`, `(*:NAME)`,
                    // `(*FAIL)`, `(*F)`.
                    self.index += 1;
                    let mut verb = String::new();
                    loop {
                        match self.peek() {
                            Some(')') => {
                                self.index += 1;
                                break;
                            }
                            Some(c) => {
                                verb.push(c);
                                self.index += 1;
                            }
                            None => {
                                return Err(
                                    "a backtracking control verb is missing its closing parenthesis."
                                        .into(),
                                );
                            }
                        }
                    }
                    match verb.as_str() {
                        "FAIL" | "F" => return Ok(vec![Inst::Fail]),
                        "ACCEPT" => return Ok(vec![Inst::Accept]),
                        "COMMIT" => return Ok(vec![Inst::Commit]),
                        "PRUNE" => return Ok(vec![Inst::Prune]),
                        // Measured live on v1.1.37.02 and v2.0.33: `(*SKIP)` prunes
                        // prior choices and advances the outer bump-along start
                        // position to where `(*SKIP)` was passed on failure.
                        "SKIP" => return Ok(vec![Inst::Skip]),
                        // Measured on the binary of v1.1.37.02: the
                        // `(*THEN)` and the `(*THEN:name)` answer the same,
                        // and the name of the verb takes no part in the
                        // match.
                        "THEN" => return Ok(vec![Inst::Then { group: None }]),
                        // The verbs of the options hold for the whole
                        // pattern: the options that they ask for were read
                        // before the pattern was compiled, and the scan
                        // that answers the compile errors refuses them
                        // anywhere but at the start.
                        "NO_START_OPT" => {
                            self.no_start_opt = true;
                            return Ok(Vec::new());
                        }
                        // The `(*UCP)` holds for the whole pattern, the
                        // way the other verbs of the options do: measured
                        // on the binary of v1.1.37.02, the `(*UCP)` in
                        // front of the pattern makes the `\d` hold the
                        // U+0663, and the verb behind the start of the
                        // pattern is `Compile error 60`.
                        "UCP" => {
                            self.ucp = true;
                            self.options.ucp = true;
                            return Ok(vec![Inst::SetOptions(self.options)]);
                        }
                        "CR" | "LF" | "CRLF" | "ANYCRLF" | "ANY" | "BSR_UNICODE"
                        | "BSR_ANYCRLF" => return Ok(Vec::new()),
                        _ => {}
                    }
                    // Measured live on v1.1.37.02 and v2.0.33: `(*SKIP:name)` skips
                    // to the position where `(*MARK:name)` was passed, and is a no-op
                    // when `name` is empty or was never marked on the branch.
                    if let Some(mark_name) = verb.strip_prefix("SKIP:") {
                        if mark_name.is_empty() {
                            return Ok(Vec::new());
                        }
                        return Ok(vec![Inst::SkipNamed(mark_name.to_string())]);
                    }
                    if verb.starts_with("THEN:") {
                        return Ok(vec![Inst::Then { group: None }]);
                    }
                    if let Some(mark_name) = verb.strip_prefix("MARK:").or_else(|| verb.strip_prefix(':')) {
                        return Ok(vec![Inst::Mark(mark_name.to_string())]);
                    }
                    return Err(format!("the engine does not carry the PCRE verb (*{verb})."));
                }
                if self.peek() == Some('?') {
                    match self.peek_next() {
                        Some(':') => {
                            self.index += 2;
                            capturing = false;
                        }
                        Some('|') => {
                            self.index += 2;
                            capturing = false;
                            branch_reset = true;
                        }
                        Some('>') => {
                            self.index += 2;
                            capturing = false;
                            atomic = true;
                        }
                        Some('=') => {
                            self.index += 2;
                            capturing = false;
                            lookaround = Some((true, false));
                        }
                        Some('!') => {
                            self.index += 2;
                            capturing = false;
                            lookaround = Some((false, false));
                        }
                        Some('<') if self.chars.get(self.index + 2) == Some(&'=') => {
                            self.index += 3;
                            capturing = false;
                            lookaround = Some((true, true));
                        }
                        Some('<') if self.chars.get(self.index + 2) == Some(&'!') => {
                            self.index += 3;
                            capturing = false;
                            lookaround = Some((false, true));
                        }
                        Some('<') => {
                            self.index += 2;
                            name = Some(self.group_name('>')?);
                        }
                        Some('\'') => {
                            self.index += 2;
                            name = Some(self.group_name('\'')?);
                        }
                        Some('P') if self.chars.get(self.index + 2) == Some(&'<') => {
                            self.index += 3;
                            name = Some(self.group_name('>')?);
                        }
                        Some('P') if self.chars.get(self.index + 2) == Some(&'=') => {
                            self.index += 3;
                            let ref_name = self.group_name(')')?;
                            return Ok(vec![Inst::BackrefNamed(ref_name)]);
                        }
                        Some('P') if self.chars.get(self.index + 2) == Some(&'>') => {
                            self.index += 3;
                            let name = self.group_name(')')?;
                            return Ok(vec![Inst::CallNamed(name)]);
                        }
                        Some('&') => {
                            self.index += 2;
                            let name = self.group_name(')')?;
                            return Ok(vec![Inst::CallNamed(name)]);
                        }
                        Some('R') if self.chars.get(self.index + 2) == Some(&')') => {
                            self.index += 3;
                            return Ok(vec![Inst::Call(0)]);
                        }
                        Some('C') => {
                            // A callout: `(?C)`, `(?C1)`, `(?C:fn)`, `(?C1:fn)`, `(?Cfn)`.
                            self.index += 2;
                            let mut inner = String::new();
                            while let Some(ch) = self.peek() {
                                if ch == ')' {
                                    break;
                                }
                                inner.push(ch);
                                self.index += 1;
                            }
                            if self.peek() != Some(')') {
                                return Err("a callout is missing its closing parenthesis.".into());
                            }
                            self.index += 1;
                            let spec = parse_callout_spec(&inner);
                            self.no_start_opt = true;
                            self.callouts.push(spec.clone());
                            return Ok(vec![Inst::Callout {
                                number: spec.number,
                                name: spec.name,
                            }]);
                        }
                        Some(digit) if digit.is_ascii_digit() => {
                            let mut digits = String::new();
                            digits.push(digit);
                            self.index += 2;
                            while let Some(d @ '0'..='9') = self.peek() {
                                digits.push(d);
                                self.index += 1;
                            }
                            if self.peek() != Some(')') {
                                return Err(
                                    "a call of a group is missing its closing parenthesis.".into(),
                                );
                            }
                            self.index += 1;
                            let number: usize = digits.parse().unwrap_or(usize::MAX);
                            return Ok(vec![Inst::Call(number)]);
                        }
                        Some('+') | Some('-')
                            if matches!(self.chars.get(self.index + 2), Some(digit) if digit.is_ascii_digit()) =>
                        {
                            // A relative call: the one that counts forward
                            // names the group that is `N` places after the
                            // groups met so far, and the one that counts
                            // back names the group that was closed last.
                            let sign = if self.peek_next() == Some('+') {
                                1i64
                            } else {
                                -1i64
                            };
                            self.index += 2;
                            let mut digits = String::new();
                            while let Some(d @ '0'..='9') = self.peek() {
                                digits.push(d);
                                self.index += 1;
                            }
                            if self.peek() != Some(')') {
                                return Err(
                                    "a call of a group is missing its closing parenthesis.".into(),
                                );
                            }
                            self.index += 1;
                            let number: i64 = digits.parse().unwrap_or(i64::MAX);
                            let target = if sign > 0 {
                                (self.groups as i64).saturating_add(number)
                            } else {
                                (self.groups as i64 + 1).saturating_sub(number)
                            };
                            if target < 1 {
                                return Err("the relative call is out of range.".into());
                            }
                            return Ok(vec![Inst::Call(target as usize)]);
                        }
                        Some('(') => {
                            self.index += 2;
                            return self.conditional();
                        }
                        Some('#') => {
                            // A comment: `(?#...)` takes no part in the
                            // match, and the official binary takes it.
                            let mut scan = self.index + 2;
                            loop {
                                match self.chars.get(scan) {
                                    Some(')') => break,
                                    Some(_) => scan += 1,
                                    None => {
                                        return Err(
                                            "a comment is missing its closing parenthesis."
                                                .into(),
                                        )
                                    }
                                }
                            }
                            self.index = scan + 1;
                            return Ok(Vec::new());
                        }
                        Some('i' | 'm' | 's' | 'U' | 'x' | 'J' | '-' | ')') => {
                            // Inline flag group `(?i:...)`, bare flag `(?i)`
                            // and the flag group that holds no flag `(?)`.
                            let mut scan = self.index + 1;
                            let mut flags = String::new();
                            while let Some(&c) = self.chars.get(scan) {
                                if matches!(c, 'i' | 'm' | 's' | 'U' | 'x' | 'J' | '-') {
                                    flags.push(c);
                                    scan += 1;
                                } else {
                                    break;
                                }
                            }
                            match self.chars.get(scan) {
                                Some(':') => {
                                    let mut next_opts = self.options;
                                    apply_option_flags(&flags, &mut next_opts);
                                    scoped_options = Some(next_opts);
                                    capturing = false;
                                    self.index = scan + 1;
                                }
                                Some(')') => {
                                    apply_option_flags(&flags, &mut self.options);
                                    self.index = scan + 1;
                                    return Ok(vec![Inst::SetOptions(self.options)]);
                                }
                                _ => {
                                    return Err("the engine carries the plain groups, the ones with a colon and the named ones, and not the others."
                                        .into());
                                }
                            }
                        }
                        _ => {
                            return Err("the engine carries the plain groups, the ones with a colon and the named ones, and not the others."
                                .into())
                        }
                    }
                }
                if self.depth >= MAX_GROUP_NESTING {
                    return Err(format!(
                        "the pattern nests groups more than {MAX_GROUP_NESTING} levels."
                    ));
                }
                if atomic {
                    let names = core::mem::take(&mut self.names);
                    let bodies = core::mem::take(&mut self.bodies);
                    let mut branch = Compiler::new(
                        self.chars,
                        self.index,
                        self.groups,
                        names,
                        self.options,
                        bodies,
                        self.depth + 1,
                    );
                    branch.next_group = self.next_group;
                    branch.no_start_opt = self.no_start_opt;
                    branch.ucp = self.ucp;
                    branch.callout_syntax = self.callout_syntax;
                    let res = branch.alternation_with_reset(branch_reset);
                    self.names = branch.names;
                    self.bodies = branch.bodies;
                    self.callouts.extend(branch.callouts);
                    res?;
                    if self.chars.get(branch.index).copied() != Some(')') {
                        return Err("a group is missing its closing parenthesis.".into());
                    }
                    self.index = branch.index + 1;
                    self.groups = branch.groups;
                    self.next_group = branch.next_group;
                    self.no_start_opt |= branch.no_start_opt;
                    self.ucp |= branch.ucp;
                    self.the_item = Some(TheItem::Group(branch.first));
                    let sub_groups = self.groups + 1;
                    let mut sub_prog = vec![Inst::Save(0)];
                    sub_prog.extend(shift_block(&branch.program, 1));
                    sub_prog.push(Inst::Save(1));
                    sub_prog.push(Inst::Match);
                    let can_memoize = program_is_memoizable(&sub_prog);
                    let sub = Regex {
                        program: sub_prog,
                        groups: sub_groups,
                        names: self.names.clone(),
                        options: self.options,
                        bodies: Vec::new(),
                        first_char: None,
                        no_start_opt: false,
                        required_end_alts: None,
                        callouts: Vec::new(),
                        can_memoize,
                    };
                    return Ok(vec![Inst::Atomic {
                        sub: Box::new(sub),
                        group: None,
                    }]);
                }
                if let Some((positive, behind)) = lookaround {
                    let names = core::mem::take(&mut self.names);
                    let bodies = core::mem::take(&mut self.bodies);
                    let mut branch = Compiler::new(
                        self.chars,
                        self.index,
                        self.groups,
                        names,
                        self.options,
                        bodies,
                        self.depth + 1,
                    );
                    branch.next_group = self.next_group;
                    branch.no_start_opt = self.no_start_opt;
                    branch.ucp = self.ucp;
                    branch.callout_syntax = self.callout_syntax;
                    let res = branch.alternation_with_reset(branch_reset);
                    self.names = branch.names;
                    self.bodies = branch.bodies;
                    self.callouts.extend(branch.callouts);
                    res?;
                    if self.chars.get(branch.index).copied() != Some(')') {
                        return Err("a group is missing its closing parenthesis.".into());
                    }
                    self.index = branch.index + 1;
                    self.groups = branch.groups;
                    self.next_group = branch.next_group;
                    self.no_start_opt |= branch.no_start_opt;
                    self.ucp |= branch.ucp;
                    let sub_groups = self.groups + 1;
                    let mut sub_prog = vec![Inst::Save(0)];
                    sub_prog.extend(shift_block(&branch.program, 1));
                    sub_prog.push(Inst::Save(1));
                    sub_prog.push(Inst::Match);
                    let can_memoize = program_is_memoizable(&sub_prog);
                    let sub = Regex {
                        program: sub_prog,
                        groups: sub_groups,
                        names: self.names.clone(),
                        options: self.options,
                        bodies: Vec::new(),
                        first_char: None,
                        no_start_opt: false,
                        required_end_alts: None,
                        callouts: Vec::new(),
                        can_memoize,
                    };
                    return Ok(vec![Inst::LookAround {
                        positive,
                        behind,
                        sub: Box::new(sub),
                    }]);
                }
                let group = if capturing {
                    self.groups += 1;
                    let g = self.groups;
                    if self.names.len() <= g {
                        self.names.resize(g + 1, None);
                    }
                    if let Some(n) = name {
                        self.names[g] = Some(n);
                    }
                    Some(g)
                } else {
                    None
                };
                // The branch of the group is compiled on its own, so that
                // the jumps inside it are counted from its own start.
                let inner_options = scoped_options.unwrap_or(self.options);
                let names = core::mem::take(&mut self.names);
                let bodies = core::mem::take(&mut self.bodies);
                let mut branch = Compiler::new(
                    self.chars,
                    self.index,
                    self.groups,
                    names,
                    inner_options,
                    bodies,
                    self.depth + 1,
                );
                branch.next_group = self.next_group;
                branch.no_start_opt = self.no_start_opt;
                branch.ucp = self.ucp;
                branch.callout_syntax = self.callout_syntax;
                let res = branch.alternation_with_reset(branch_reset);
                self.names = branch.names;
                self.bodies = branch.bodies;
                self.callouts.extend(branch.callouts);
                res?;
                if self.chars.get(branch.index).copied() != Some(')') {
                    return Err("a group is missing its closing parenthesis.".into());
                }
                self.index = branch.index + 1;
                self.groups = branch.groups;
                self.next_group = branch.next_group;
                self.no_start_opt |= branch.no_start_opt;
                self.ucp |= branch.ucp;
                self.the_item = Some(TheItem::Group(branch.first));
                if let Some(opts) = scoped_options {
                    let mut block = vec![Inst::SetOptions(opts)];
                    block.extend(shift_block(&branch.program, 1));
                    block.push(Inst::SetOptions(self.options));
                    return Ok(block);
                }
                let Some(group) = group else {
                    return Ok(branch.program);
                };
                // The body of the group is kept for the calls: a call takes
                // the body of the group, and the body is the branch without
                // the saves that open it and close it.
                self.bodies.push((group, branch.program.clone()));
                // The block of the group: the save that opens it, the
                // branch, and the save that closes it. The save is one
                // place before the branch, so the jumps move by one.
                let mut block = vec![Inst::Save(group * 2)];
                block.extend(shift_block(&branch.program, 1));
                block.push(Inst::Save(group * 2 + 1));
                Ok(block)
            }
            '[' => self.class(),
            '.' => Ok(vec![Inst::Any]),
            '^' => Ok(vec![Inst::AssertStart]),
            '$' => Ok(vec![Inst::AssertEnd]),
            '\\' => self.escape(false),
            ')' => Err("a closing parenthesis without an opening one.".into()),
            other
                if is_a_high_surrogate_stand_in(other)
                    && !self.peek().is_some_and(is_a_low_surrogate_stand_in) =>
            {
                Ok(vec![Inst::Fail])
            }
            other => Ok(vec![Inst::Char(other)]),
        }
    }

    /// The name of a named group, up to the character that closes it.
    ///
    /// A name may be empty: the official binary takes `(?P<>...)` and
    /// `(?''...)`, and it refuses the empty name of `(?<>...)` while it
    /// compiles -- the scan that answers the compile errors refuses it
    /// before the engine reads it.
    fn group_name(&mut self, close: char) -> Result<String, String> {
        let mut name = String::new();
        loop {
            let Some(character) = self.peek() else {
                return Err("a named group is missing its closing delimiter.".into());
            };
            self.index += 1;
            if character == close {
                break;
            }
            name.push(character);
        }
        Ok(name)
    }

    /// A conditional group: `(?(1)then|else)`, `(?(name)then|else)`,
    /// `(?(+1)then|else)`, `(?(DEFINE)...)`, `(?(?=...)then|else)` and
    /// `(?(R)then|else)`.
    fn conditional(&mut self) -> Result<Vec<Inst>, String> {
        let condition = self.the_condition()?;
        // The relative condition is asked before the branches are compiled,
        // so that the groups it counts are the ones that were met before
        // the condition.
        let condition = match condition {
            TheCondition::Relative(sign, number) => {
                let target = if sign > 0 {
                    self.groups as i64 + number
                } else {
                    self.groups as i64 + 1 - number
                };
                if target < 1 {
                    return Err("the relative condition is out of range.".into());
                }
                TheCondition::Group(target as usize)
            }
            other => other,
        };
        let (branches, first) = self.the_branches()?;
        if self.peek() != Some(')') {
            return Err("a conditional group is missing its closing parenthesis.".into());
        }
        self.index += 1;
        if matches!(condition, TheCondition::Define) {
            // The groups of a `(?(DEFINE)...)` are there to be called, and
            // the group itself takes no part in the match.
            self.the_item = Some(TheItem::Silent);
            return Ok(Vec::new());
        }
        if branches.len() > 2 {
            return Err("a conditional group holds more than two branches.".into());
        }
        let group_first = if branches.len() < 2 {
            First::None
        } else {
            first
        };
        let then_branch = branches.first().cloned().unwrap_or_default();
        let else_branch = match branches.get(1) {
            Some(branch) => branch.clone(),
            None => {
                // The branch that is not there. When the condition is a
                // lookahead that holds, the official binary asks for the end
                // of the text; every other condition answers nothing.
                if matches!(
                    condition,
                    TheCondition::Look {
                        positive: true,
                        behind: false,
                        ..
                    }
                ) {
                    vec![Inst::AssertEndOfText]
                } else {
                    Vec::new()
                }
            }
        };
        let mut program: Vec<Inst> = Vec::new();
        program.push(Inst::BranchOn {
            condition: Condition::Group(0),
            yes: 0,
            no: 0,
        });
        let yes_at = program.len();
        program.extend(shift_block(&then_branch, yes_at));
        let jump_at = program.len();
        program.push(Inst::Jmp(0));
        let no_at = program.len();
        program.extend(shift_block(&else_branch, no_at));
        let end = program.len();
        program[jump_at] = Inst::Jmp(end);
        program[0] = match condition {
            TheCondition::Group(group) => Inst::BranchOn {
                condition: Condition::Group(group),
                yes: yes_at,
                no: no_at,
            },
            TheCondition::Named(name) => Inst::BranchOnNamed {
                name,
                yes: yes_at,
                no: no_at,
            },
            TheCondition::Recursion(group) => Inst::BranchOn {
                condition: Condition::Recursion(group),
                yes: yes_at,
                no: no_at,
            },
            TheCondition::Look {
                positive,
                behind,
                sub,
            } => Inst::BranchOnLook {
                positive,
                behind,
                sub,
                yes: yes_at,
                no: no_at,
            },
            TheCondition::Relative(..) | TheCondition::Define => {
                return Err("the condition of a conditional group is not one.".into());
            }
        };
        self.the_item = Some(TheItem::Group(group_first));
        Ok(program)
    }

    /// The condition of a conditional group, and the place after it.
    fn the_condition(&mut self) -> Result<TheCondition, String> {
        if self.peek() == Some('?') {
            let lookaround = match self.peek_next() {
                Some('=') => {
                    self.index += 2;
                    Some((true, false))
                }
                Some('!') => {
                    self.index += 2;
                    Some((false, false))
                }
                Some('<')
                    if matches!(self.chars.get(self.index + 2), Some('=') | Some('!')) =>
                {
                    let positive = self.chars[self.index + 2] == '=';
                    self.index += 3;
                    Some((positive, true))
                }
                _ => return Err("the engine does not carry this condition.".into()),
            };
            if self.depth >= MAX_GROUP_NESTING {
                return Err(format!(
                    "the pattern nests groups more than {MAX_GROUP_NESTING} levels."
                ));
            }
            let (positive, behind) = lookaround.unwrap_or((true, false));
            let names = core::mem::take(&mut self.names);
            let bodies = core::mem::take(&mut self.bodies);
            let mut branch = Compiler::new(
                self.chars,
                self.index,
                self.groups,
                names,
                self.options,
                bodies,
                self.depth + 1,
            );
            branch.next_group = self.next_group;
            branch.no_start_opt = self.no_start_opt;
            branch.ucp = self.ucp;
            branch.callout_syntax = self.callout_syntax;
            let res = branch.alternation();
            self.names = branch.names;
            self.bodies = branch.bodies;
            self.callouts.extend(branch.callouts);
            res?;
            if self.chars.get(branch.index).copied() != Some(')') {
                return Err("the assertion of a condition is missing its closing parenthesis.".into());
            }
            self.index = branch.index + 1;
            self.groups = branch.groups;
            self.next_group = branch.next_group;
            self.no_start_opt |= branch.no_start_opt;
            self.ucp |= branch.ucp;
            let sub_groups = self.groups + 1;
            let mut sub_prog = vec![Inst::Save(0)];
            sub_prog.extend(shift_block(&branch.program, 1));
            sub_prog.push(Inst::Save(1));
            sub_prog.push(Inst::Match);
                let can_memoize = program_is_memoizable(&sub_prog);
                let sub = Regex {
                    program: sub_prog,
                    groups: sub_groups,
                    names: self.names.clone(),
                    options: self.options,
                    bodies: Vec::new(),
                    first_char: None,
                    no_start_opt: false,
                    required_end_alts: None,
                    callouts: Vec::new(),
                    can_memoize,
                };
                return Ok(TheCondition::Look {
                positive,
                behind,
                sub: Box::new(sub),
            });
        }
        let sign = match self.peek() {
            Some('+') => Some(1i64),
            Some('-') => Some(-1i64),
            _ => None,
        };
        if sign.is_some() {
            self.index += 1;
        }
        let mut inner = String::new();
        while let Some(character) = self.peek() {
            if character == ')' {
                break;
            }
            if character.is_ascii_alphanumeric() || character == '_' {
                inner.push(character);
                self.index += 1;
            } else {
                return Err("the condition of a conditional group is not a group.".into());
            }
        }
        if self.peek() != Some(')') {
            return Err("the condition of a conditional group is missing its closing parenthesis.".into());
        }
        self.index += 1;
        if inner == "DEFINE" {
            return Ok(TheCondition::Define);
        }
        if sign.is_none() {
            if inner == "R" {
                return Ok(TheCondition::Recursion(None));
            }
            if let Some(rest) = inner.strip_prefix('R')
                && !rest.is_empty()
                && rest.chars().all(|c| c.is_ascii_digit())
            {
                let number: usize = rest.parse().unwrap_or(usize::MAX);
                return Ok(TheCondition::Recursion(if number == 0 {
                    None
                } else {
                    Some(number)
                }));
            }
        }
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
            let number: i64 = inner.parse().unwrap_or(i64::MAX);
            return Ok(match sign {
                Some(sign) => TheCondition::Relative(sign, number),
                None => TheCondition::Group(number as usize),
            });
        }
        if sign.is_some() {
            return Err("a relative condition needs a group number.".into());
        }
        Ok(TheCondition::Named(inner))
    }

    /// The escape of a pattern.
    fn escape(&mut self, in_class: bool) -> Result<Vec<Inst>, String> {
        let Some(character) = self.peek() else {
            return Err("the pattern ends with a backslash.".into());
        };
        self.index += 1;
        if !in_class {
            match character {
                '1'..='9' => {
                    let mut n = (character as usize) - ('0' as usize);
                    while let Some(d @ '0'..='9') = self.peek() {
                        let next_n = n * 10 + ((d as usize) - ('0' as usize));
                        if next_n <= self.groups {
                            n = next_n;
                            self.index += 1;
                        } else {
                            break;
                        }
                    }
                    return Ok(vec![Inst::Backref(n)]);
                }
                'k' => {
                    let close = match self.peek() {
                        Some('<') => '>',
                        Some('\'') => '\'',
                        Some('{') => '}',
                        _ => {
                            return Err(
                                "a named backreference needs <name>, 'name', or {name}.".into()
                            );
                        }
                    };
                    self.index += 1;
                    let ref_name = self.group_name(close)?;
                    return Ok(vec![Inst::BackrefNamed(ref_name)]);
                }
                'g' => {
                    return self.parse_g_backref();
                }
                _ => {}
            }
        }
        Ok(match character {
            'd' => vec![the_class_of(Named::Digit, false, self.ucp)],
            'D' => vec![the_class_of(Named::Digit, true, self.ucp)],
            'w' => vec![the_class_of(Named::Word, false, self.ucp)],
            'W' => vec![the_class_of(Named::Word, true, self.ucp)],
            's' => vec![the_class_of(Named::Whitespace, false, self.ucp)],
            'S' => vec![the_class_of(Named::Whitespace, true, self.ucp)],
            // Measured on the binary of v1.1.37.02: the `\v` is the vertical
            // white space, inside a class as much as outside one, and it is
            // not the letter `v`.
            'v' => vec![Inst::Class {
                negated: false,
                items: vec![ClassItem::Named(Named::Vertical)],
            }],
            'V' => vec![Inst::Class {
                negated: true,
                items: vec![ClassItem::Named(Named::Vertical)],
            }],
            'b' => vec![Inst::AssertBoundary(true)],
            'B' => vec![Inst::AssertBoundary(false)],
            'A' if !in_class => vec![Inst::AssertStartOfSubject],
            'z' if !in_class => vec![Inst::AssertEndOfText],
            'Z' if !in_class => vec![Inst::AssertEndOrFinalNewline],
            'G' if !in_class => vec![Inst::AssertFirstMatchPos],
            'K' => {
                if in_class {
                    vec![Inst::Char('K')]
                } else {
                    vec![Inst::ResetStart]
                }
            }
            'R' => {
                // One newline sequence outside a class, and the letter
                // inside one.
                if in_class {
                    vec![Inst::Char('R')]
                } else {
                    vec![Inst::NewlineSeq]
                }
            }
            'n' => vec![Inst::Char('\n')],
            'r' => vec![Inst::Char('\r')],
            't' => vec![Inst::Char('\t')],
            '0' => vec![Inst::Char('\0')],
            'x' => return self.hex_escape(),
            'Q' => {
                // The literals of `\Q...\E`: everything up to the `\E`, or
                // up to the end of the pattern, is a literal.
                let mut program = Vec::new();
                while let Some(&character) = self.chars.get(self.index) {
                    if character == '\\' && self.chars.get(self.index + 1) == Some(&'E') {
                        self.index += 2;
                        break;
                    }
                    program.push(Inst::Char(character));
                    self.index += 1;
                }
                return Ok(program);
            }
            'p' | 'P' => {
                // The property `\p{Any}` holds every character and the
                // `\P{Any}` holds none: measured on the binary of
                // v1.1.37.02 the `\p{Any}` holds the newline that the `.`
                // refuses and a code point outside the BMP, and the
                // `\P{Any}a` finds nothing. The other properties are the
                // tables of the general categories and of the scripts of the
                // Unicode 6.0.0, which the module `unicode` carries: measured
                // on the same binary, the `\p{L}` holds the `a` and not the
                // U+0345, the `\p{Nd}` holds the `7` and not the U+00B2, and
                // the `\p{Z}` holds the U+180E.
                let negated = character == 'P';
                let name = if self.peek() == Some('{') {
                    self.index += 1;
                    let start = self.index;
                    while let Some(&next) = self.chars.get(self.index) {
                        if next == '}' {
                            break;
                        }
                        self.index += 1;
                    }
                    if self.chars.get(self.index) != Some(&'}') {
                        return Err("a property that is not closed with a brace.".into());
                    }
                    let name: String = self.chars[start..self.index].iter().collect();
                    self.index += 1;
                    name
                } else {
                    // The one-letter spelling of a category: `\pL`.
                    match self.peek() {
                        Some(letter) if is_a_single_property(letter) => {
                            self.index += 1;
                            letter.to_string()
                        }
                        _ => return Err("a property that names no table.".into()),
                    }
                };
                // The `^` in front of the name inside the braces is the
                // negation, the way PCRE spells it: measured on the binary
                // of v1.1.37.02, the `\p{^L}` holds the `7` and not the
                // `a`, and the `\p{^Any}` holds nothing.
                let (name, negated) = match name.strip_prefix('^') {
                    Some(name) => (name.to_string(), !negated),
                    None => (name, negated),
                };
                // The property `Xps` and the `Xsp` are the white spaces of
                // PCRE, which are not a category of the Unicode.
                if name == "Any" {
                    return Ok(vec![Inst::Class {
                        negated,
                        items: vec![ClassItem::Named(Named::Any)],
                    }]);
                }
                if !unicode::is_a_name(&name) {
                    return Err(format!("the property {name} is not one that the engine carries."));
                }
                return Ok(vec![Inst::Class {
                    negated: false,
                    items: vec![ClassItem::Property { name, negated }],
                }]);
            }
            // The `\<` is the letter and not the boundary of a word:
            // measured on v1.1.37.02, the `\<` of the text `<` finds the
            // `<` at the place one and the `\<a` of `abc` finds nothing. The
            // `\=` of the text `=` finds the `=` the same way.
            '<' => vec![Inst::Char('<')],
            other if is_a_high_surrogate_stand_in(other) => vec![Inst::Fail],
            other => vec![Inst::Char(other)],
        })
    }

    /// The escape `\x`, `\x41` and `\x{41}`.
    ///
    /// A `\x` that holds no hexadecimal digits -- `\x`, `\xg`, `\x{zz}` and
    /// `\x{41` -- is taken by the official binary, and it matches nothing:
    /// an empty class answers the same.
    fn hex_escape(&mut self) -> Result<Vec<Inst>, String> {
        if self.peek() == Some('{') {
            let mut scan = self.index + 1;
            let mut digits = String::new();
            while let Some(&character) = self.chars.get(scan) {
                if character.is_ascii_hexdigit() {
                    digits.push(character);
                    scan += 1;
                } else {
                    break;
                }
            }
            if !digits.is_empty() && self.chars.get(scan) == Some(&'}') {
                self.index = scan + 1;
                return Ok(vec![the_character_of_the_code(&digits)]);
            }
            return Ok(vec![Inst::Class {
                negated: false,
                items: Vec::new(),
            }]);
        }
        let mut digits = String::new();
        for _ in 0..2 {
            match self.peek() {
                Some(digit) if digit.is_ascii_hexdigit() => {
                    digits.push(digit);
                    self.index += 1;
                }
                _ => break,
            }
        }
        if digits.is_empty() {
            return Ok(vec![Inst::Class {
                negated: false,
                items: Vec::new(),
            }]);
        }
        Ok(vec![the_character_of_the_code(&digits)])
    }

    /// The POSIX class that sits at a place of a class -- `[:alpha:]` and
    /// `[:^alpha:]` -- with the place after it, when one sits there.
    fn the_posix_class_at(&self, at: usize) -> Option<(Named, bool, usize)> {
        if self.chars.get(at + 1) != Some(&':') {
            return None;
        }
        let mut scan = at + 2;
        while let Some(&character) = self.chars.get(scan) {
            if character.is_alphanumeric() || character == '_' || character == '^' {
                scan += 1;
            } else {
                break;
            }
        }
        if self.chars.get(scan) != Some(&':') || self.chars.get(scan + 1) != Some(&']') {
            return None;
        }
        let name: String = self.chars[at + 2..scan].iter().collect();
        let (negated, name) = match name.strip_prefix('^') {
            Some(rest) => (true, rest),
            None => (false, name.as_str()),
        };
        Some((the_named_class_of_the_posix_name(name)?, negated, scan + 2))
    }

    /// A character class: `[abc]`, `[^a-z]`, `[\\d]`.
    fn class(&mut self) -> Result<Vec<Inst>, String> {
        let negated = self.peek() == Some('^');
        if negated {
            self.index += 1;
        }
        let mut items: Vec<ClassItem> = Vec::new();
        let mut first = true;
        loop {
            let Some(character) = self.peek() else {
                return Err("a character class is missing its closing bracket.".into());
            };
            if character == ']' && !first {
                self.index += 1;
                break;
            }
            first = false;
            self.index += 1;
            if character == '\\' && self.peek() == Some('Q') {
                // The literals of `\Q...\E` join the class.
                self.index += 1;
                while let Some(&literal) = self.chars.get(self.index) {
                    if literal == '\\' && self.chars.get(self.index + 1) == Some(&'E') {
                        self.index += 2;
                        break;
                    }
                    items.push(ClassItem::Single(literal));
                    self.index += 1;
                }
                continue;
            }
            if character == '[' {
                // A POSIX class inside the class: `[:alpha:]`.
                if let Some((named, negated, after)) = self.the_posix_class_at(self.index - 1) {
                    items.push(if negated {
                        ClassItem::NotNamed(named)
                    } else {
                        ClassItem::Named(named)
                    });
                    self.index = after;
                    continue;
                }
            }
            let low = if character == '\\' {
                let escaped = self.escape(true)?;
                match escaped.first() {
                    Some(Inst::Char(character)) => *character,
                    Some(Inst::Class {
                        negated,
                        items: named,
                    }) => {
                        // A named class inside a class: the items of the
                        // named class join the class. The dash that follows
                        // it is a literal dash, the way the official binary
                        // reads it.
                        for item in named {
                            items.push(if *negated {
                                match item {
                                    ClassItem::Named(named) => ClassItem::NotNamed(*named),
                                    ClassItem::NotNamed(named) => ClassItem::Named(*named),
                                    other => other.clone(),
                                }
                            } else {
                                item.clone()
                            });
                        }
                        continue;
                    }
                    _ => {
                        return Err(
                            "only a character or a named class can sit inside a class.".into()
                        );
                    }
                }
            } else {
                character
            };
            // A range: `a-z`.
            if self.peek() == Some('-')
                && self.peek_next() != Some(']')
                && self.peek_next().is_some()
            {
                self.index += 1;
                let Some(high) = self.peek() else {
                    return Err("a character class is missing its closing bracket.".into());
                };
                self.index += 1;
                if high == '\\' {
                    match self.escape(true)?.first() {
                        Some(Inst::Char(character)) => {
                            items.push(ClassItem::Range(low, *character));
                        }
                        Some(Inst::Class {
                            negated,
                            items: named,
                        }) => {
                            // The second end of a range that is a class of
                            // its own: the official binary reads the dash
                            // as a literal dash, and takes the class.
                            items.push(ClassItem::Single(low));
                            items.push(ClassItem::Single('-'));
                            for item in named {
                                items.push(if *negated {
                                    match item {
                                        ClassItem::Named(named) => ClassItem::NotNamed(*named),
                                        ClassItem::NotNamed(named) => ClassItem::Named(*named),
                                        other => other.clone(),
                                    }
                                } else {
                                    item.clone()
                                });
                            }
                        }
                        _ => {
                            return Err(
                                "only a character or a named class can sit inside a class.".into(),
                            );
                        }
                    }
                    continue;
                }
                items.push(ClassItem::Range(low, high));
                continue;
            }
            items.push(ClassItem::Single(low));
        }
        Ok(vec![Inst::Class { negated, items }])
    }

    /// Parse a `\g` backreference: `\g{N}`, `\g{-N}`, `\g{name}`, `\g<name>`,
    /// `\g'name'`, `\gN`, `\g-N`.
    fn parse_g_backref(&mut self) -> Result<Vec<Inst>, String> {
        match self.peek() {
            Some('{') => {
                self.index += 1;
                let inner = self.group_name('}')?;
                self.resolve_g_spec(&inner)
            }
            Some('<') => {
                self.index += 1;
                let inner = self.group_name('>')?;
                self.resolve_g_call(&inner)
            }
            Some('\'') => {
                self.index += 1;
                let inner = self.group_name('\'')?;
                self.resolve_g_call(&inner)
            }
            Some('-') => {
                self.index += 1;
                let mut digits = String::new();
                while let Some(d @ '0'..='9') = self.peek() {
                    digits.push(d);
                    self.index += 1;
                }
                if digits.is_empty() {
                    return Err("a relative backreference needs a group number.".into());
                }
                let rel: usize = digits
                    .parse()
                    .map_err(|_| "the backreference number is too large.".to_string())?;
                if rel == 0 || rel > self.groups {
                    return Err("the relative backreference is out of range.".into());
                }
                Ok(vec![Inst::Backref(self.groups + 1 - rel)])
            }
            Some('1'..='9') => {
                let mut digits = String::new();
                while let Some(d @ '0'..='9') = self.peek() {
                    digits.push(d);
                    self.index += 1;
                }
                let n: usize = digits
                    .parse()
                    .map_err(|_| "the backreference number is too large.".to_string())?;
                Ok(vec![Inst::Backref(n)])
            }
            _ => Err("a \\g backreference needs a group number or name.".into()),
        }
    }

    fn resolve_g_call(&self, inner: &str) -> Result<Vec<Inst>, String> {
        if let Some(rest) = inner.strip_prefix('-')
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            let rel: usize = rest
                .parse()
                .map_err(|_| "the subroutine number is too large.".to_string())?;
            if rel == 0 || rel > self.groups {
                return Err("the relative subroutine call is out of range.".into());
            }
            return Ok(vec![Inst::Call(self.groups + 1 - rel)]);
        }
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
            let n: usize = inner
                .parse()
                .map_err(|_| "the subroutine number is too large.".to_string())?;
            return Ok(vec![Inst::Call(n)]);
        }
        Ok(vec![Inst::CallNamed(inner.to_string())])
    }

    /// Interpret the interior of `\g{...}` as an absolute number, relative
    /// offset (`-N`), or named group.
    fn resolve_g_spec(&self, inner: &str) -> Result<Vec<Inst>, String> {
        if let Some(rest) = inner.strip_prefix('-')
            && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                let rel: usize = rest
                    .parse()
                    .map_err(|_| "the backreference number is too large.".to_string())?;
                if rel == 0 || rel > self.groups {
                    return Err("the relative backreference is out of range.".into());
                }
                return Ok(vec![Inst::Backref(self.groups + 1 - rel)]);
            }
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
            let n: usize = inner
                .parse()
                .map_err(|_| "the backreference number is too large.".to_string())?;
            if n == 0 {
                return Err("a backreference number must be greater than zero.".into());
            }
            return Ok(vec![Inst::Backref(n)]);
        }
        Ok(vec![Inst::BackrefNamed(inner.to_string())])
    }
}

/// Resolve every `Inst::BackrefNamed` in `program` (including inside nested
/// lookarounds) against the compiled group name table.
fn resolve_named_backrefs(program: &mut [Inst], names: &[Option<String>]) -> Result<(), String> {
    for inst in program.iter_mut() {
        match inst {
            Inst::BackrefNamed(ref_name) => {
                // The case of the letters is a part of the name.
                let group = names
                    .iter()
                    .position(|candidate| candidate.as_deref() == Some(ref_name.as_str()))
                    .ok_or_else(|| format!("backreference to unknown group: {ref_name}"))?;
                *inst = Inst::Backref(group);
            }
            Inst::LookAround { sub, .. }
            | Inst::Atomic { sub, .. }
            | Inst::BranchOnLook { sub, .. } => {
                resolve_named_backrefs(&mut sub.program, names)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// The number of the group a name belongs to, the way PCRE reads the name.
///
/// The case of the letters is a part of the name: a name that only differs
/// in the case belongs to no group.
fn the_group_of_the_name(names: &[Option<String>], name: &str) -> Option<usize> {
    names
        .iter()
        .position(|candidate| candidate.as_deref() == Some(name))
}

/// Resolve every `Inst::CallNamed` and `Inst::BranchOnNamed` in `program`
/// (including inside nested look-arounds) against the group name table.
fn resolve_the_named_calls(program: &mut [Inst], names: &[Option<String>]) -> Result<(), String> {
    for inst in program.iter_mut() {
        match inst {
            Inst::CallNamed(name) => {
                let group = the_group_of_the_name(names, name)
                    .ok_or_else(|| format!("call of unknown group: {name}"))?;
                *inst = Inst::Call(group);
            }
            Inst::BranchOnNamed { name, yes, no } => {
                let group = the_group_of_the_name(names, name)
                    .ok_or_else(|| format!("condition of unknown group: {name}"))?;
                let (yes, no) = (*yes, *no);
                *inst = Inst::BranchOn {
                    condition: Condition::Group(group),
                    yes,
                    no,
                };
            }
            Inst::LookAround { sub, .. } | Inst::Atomic { sub, .. } => {
                resolve_the_named_calls(&mut sub.program, names)?;
            }
            Inst::BranchOnLook { sub, .. } => {
                resolve_the_named_calls(&mut sub.program, names)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// The options that the verbs of the start of a pattern ask for.
///
/// The official binary takes a verb of the options only at the start of the
/// pattern, or behind another verb of the options, and the scan that answers
/// the compile errors refuses it anywhere else; the options that the verbs
/// of the start ask for hold for the whole pattern.
fn apply_the_option_verbs(pattern: &str, mut options: Options) -> Options {
    let chars: Vec<char> = pattern.chars().collect();
    let mut at = 0usize;
    while chars.get(at) == Some(&'(') && chars.get(at + 1) == Some(&'*') {
        let mut scan = at + 2;
        while let Some(character) = chars.get(scan) {
            if *character == ')' {
                break;
            }
            scan += 1;
        }
        if chars.get(scan) != Some(&')') {
            break;
        }
        let name: String = chars[at + 2..scan].iter().collect();
        match name.as_str() {
            "CR" => options.newline = Newline::Cr,
            "LF" => options.newline = Newline::Lf,
            "CRLF" => options.newline = Newline::CrLf,
            "ANYCRLF" => options.newline = Newline::AnyCrLf,
            "ANY" => options.newline = Newline::Any,
            "BSR_UNICODE" => options.bsr_anycrlf = false,
            "BSR_ANYCRLF" => options.bsr_anycrlf = true,
            // The verbs of the options that name no convention do not end
            // the scan: measured on the binary of v1.1.37.02, the
            // `(*NO_START_OPT)(*LF)a.b` of `a\nb` finds nothing, so the
            // `(*LF)` that follows the other verb is the one that holds.
            // The `(*UCP)` is read by the compiler itself, which sets the
            // verb of the whole pattern and the options of it.
            "NO_START_OPT" | "UCP" => {}
            _ => break,
        }
        at = scan + 1;
    }
    options
}

/// The instruction of a hexadecimal escape: the character of the value,
/// and a class that holds nothing when the value is not a character.
fn the_character_of_the_code(digits: &str) -> Inst {
    match u32::from_str_radix(digits, 16).ok().and_then(char::from_u32) {
        Some(character) => Inst::Char(character),
        None => Inst::Class {
            negated: false,
            items: Vec::new(),
        },
    }
}

// -- the compile errors of PCRE ---------------------------------------------------

/// The text of a compile error of PCRE, by the number of it.
///
/// The numbers and the texts are the ones of the table of PCRE that the
/// official binaries answer with: measured on the v1.1.37.02, and the same
/// on the v2.0.33 and on the 2.1-alpha.39.
fn the_text_of_the_error(code: u32) -> &'static str {
    match code {
        1 => "\\ at end of pattern",
        4 => "numbers out of order in {} quantifier",
        5 => "number too big in {} quantifier",
        6 => "missing terminating ] for character class",
        8 => "range out of order in character class",
        9 => "nothing to repeat",
        12 => "unrecognized character after (? or (?-",
        13 => "POSIX named classes are supported only within a class",
        14 => "missing )",
        15 => "reference to non-existent subpattern",
        18 => "missing ) after comment",
        22 => "unmatched parentheses",
        25 => "lookbehind assertion is not fixed length",
        27 => "conditional group contains more than two branches",
        24 => "unrecognized character after (?<",
        39 => "closing ) for (?C expected",
        29 => "(?R or (?[+-]digits must be followed by )",
        30 => "unknown POSIX class name",
        34 => "character value in \\x{...} sequence is too large",
        40 => "recursive call could loop indefinitely",
        41 => "unrecognized character after (?P",
        42 => "syntax error in subpattern name (missing terminator)",
        43 => "two named subpatterns have the same name",
        46 => "malformed \\P or \\p sequence",
        47 => "unknown property name after \\P or \\p",
        57 => {
            "\\g is not followed by a braced, angle-bracketed, or quoted name/number or by a plain number"
        }
        58 => "a numbered reference must not be zero",
        60 => "(*VERB) not recognized",
        62 => "subpattern name expected",
        65 => "different names for subpatterns of the same number are not allowed",
        66 => "(*MARK) must have an argument",
        69 => "\\k is not followed by a braced, angle-bracketed, or quoted name",
        73 => "disallowed Unicode code point (>= 0xd800 && <= 0xdfff)",
        _ => "unknown error",
    }
}

/// The message of a compile error, the way the official binary writes it.
fn compile_error(code: u32, offset: usize) -> String {
    format!(
        "Compile error {code} at offset {offset}: {}",
        the_text_of_the_error(code)
    )
}

/// A reference that is checked when the whole pattern was read.
#[derive(Debug, Clone)]
enum Reference {
    /// The number of a group: `\1`, `\g{1}`, `\g1` and `(?1)`.
    Group {
        number: usize,
        /// The offset of the message when the group is not there.
        offset: usize,
        /// The offset of the message when the number is the zero.
        zero_offset: usize,
    },
    /// A number that counts from the groups met so far: `\g{-1}`, `(?+1)`
    /// and `(?-1)`. The whole match is the group zero, and a relative
    /// reference may name it.
    Relative {
        by: i64,
        from: usize,
        offset: usize,
        zero_offset: usize,
    },
    /// The name of a group: `\k<a>`, `(?P=a)`, `(?P>a)`, `(?&a)`, `\g{a}`.
    Name { name: String, offset: usize },
}

/// One group that is open while the scan reads the pattern.
struct Frame {
    /// The number of the capturing group, when it is one.
    number: Option<usize>,
    /// The name of the group, when it has one.
    name: Option<String>,
    /// Whether the branch that is being read took something.
    consumed: bool,
    /// What `consumed` was before the item that was read last.
    consumed_before: bool,
    /// Whether a branch that was read before could take nothing.
    any_could_be_empty: bool,
    /// Whether the group takes no part in the width of what is around it.
    zero_width: bool,
    /// Whether the group is a conditional one.
    conditional: bool,
    /// The bars that the conditional group read.
    bars: usize,
    /// The width of the branch that is being read.
    width: TheWidth,
    /// The width of the branch before the item that was read last.
    width_before_the_atom: TheWidth,
    /// The width of the item that was read last.
    the_atom: TheWidth,
    /// Whether the item that was read last is a group.
    the_atom_is_a_group: bool,
    /// The widths of the branches that were read before this one.
    widths: Vec<TheWidth>,
    /// Whether a call of a group was read in the frame.
    holds_a_call: bool,
    /// Whether an item that is not of one width was read after the first
    /// call of the branch that is being read.
    variable_after_a_call: bool,
    /// Whether the frame is the body of a lookbehind.
    lookbehind: bool,
    /// Where the calls that were read inside a lookbehind started.
    calls_at_open: usize,
    /// Saved `dupnames` state when entering a scoped inline flag group `(?J:...)`.
    dupnames_before: Option<bool>,
    /// Branch-reset group `(?|...)`: `(start_groups, max_groups)`.
    branch_reset: Option<(usize, usize)>,
}

impl Frame {
    /// A frame of a group.
    fn new(
        number: Option<usize>,
        name: Option<String>,
        zero_width: bool,
        conditional: bool,
        calls_at_open: usize,
    ) -> Self {
        Self {
            number,
            name,
            consumed: false,
            consumed_before: false,
            any_could_be_empty: false,
            zero_width,
            conditional,
            bars: 0,
            width: TheWidth::Fixed(0),
            width_before_the_atom: TheWidth::Fixed(0),
            the_atom: TheWidth::Fixed(0),
            the_atom_is_a_group: false,
            widths: Vec::new(),
            holds_a_call: false,
            variable_after_a_call: false,
            lookbehind: false,
            calls_at_open,
            dupnames_before: None,
            branch_reset: None,
        }
    }
}

/// What the scan that answers the compile errors knows about the width of
/// the branch of a pattern that it is reading.
///
/// The official binary takes a lookbehind only when every way through each
/// of its branches is of one length, so the scan has to know the width of
/// the branches that sit inside the body of a lookbehind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TheWidth {
    /// Every item that was read takes exactly this many characters.
    Fixed(usize),
    /// An item that was read may take more than one number of characters.
    Variable,
    /// A call of a group was read: the width of the call is known only when
    /// the whole pattern was read.
    Call,
}

impl TheWidth {
    /// The width of a branch that took an item of the width `other` after
    /// the items that gave it this width.
    ///
    /// The first item that is not of one width is the one that the official
    /// binary answers about, so a call that comes before an item that is not
    /// of one width is still the one that is answered about.
    fn and(self, other: TheWidth) -> TheWidth {
        match (self, other) {
            (TheWidth::Fixed(one), TheWidth::Fixed(other)) => TheWidth::Fixed(one + other),
            (TheWidth::Fixed(_), other) => other,
            (other, TheWidth::Fixed(_)) => other,
            (TheWidth::Call, _) => TheWidth::Call,
            (TheWidth::Variable, TheWidth::Call) => TheWidth::Variable,
            (TheWidth::Variable, TheWidth::Variable) => TheWidth::Variable,
        }
    }
}

/// The width of a frame whose branches are these.
///
/// The first branch that is not of one width is the one that the official
/// binary answers about; when every branch is of one width, the branches of
/// a group that is not the body of a lookbehind have to be of the same one.
fn the_width_of_the_branches(branches: &[TheWidth]) -> TheWidth {
    if let Some(offender) = branches
        .iter()
        .find(|width| !matches!(width, TheWidth::Fixed(_)))
    {
        return *offender;
    }
    let mut widths = branches.iter().filter_map(|width| match width {
        TheWidth::Fixed(width) => Some(*width),
        _ => None,
    });
    match widths.next() {
        Some(first) if widths.all(|width| width == first) => TheWidth::Fixed(first),
        _ => TheWidth::Variable,
    }
}

/// What the scan keeps for a lookbehind whose body is being read.
#[derive(Debug, Default)]
struct TheBodyOfTheLookbehind {
    /// The branches that are not of one length: the offset where the branch
    /// ended, the width of the branch, and whether an item that is not of
    /// one width was read after the first call of the branch.
    offenders: Vec<(usize, TheWidth, bool)>,
}

/// A lookbehind whose message is answered when the whole pattern was read,
/// because the width of a call is known only then.
#[derive(Debug)]
struct TheDeferredLookbehind {
    /// The calls that were read inside the body.
    calls: Vec<Reference>,
    /// The branches that are not of one length.
    offenders: Vec<(usize, TheWidth, bool)>,
}

/// The kind of a quantifier, for the width of the item that it repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TheQuantifier {
    /// `*`, `+`, `?`, `{n,m}` and `{n,}`: the item may be taken a number of
    /// times that is not one.
    Any,
    /// `{n}` and `{n,n}`: the item is taken exactly this number of times.
    Count(usize),
}

/// The offset of the message of a reference.
fn the_offset_of_the_reference(reference: &Reference) -> usize {
    match reference {
        Reference::Group { offset, .. } => *offset,
        Reference::Relative { offset, .. } => *offset,
        Reference::Name { offset, .. } => *offset,
    }
}

/// The group that a call names.
enum TheTargetOfTheCall {
    /// `(?1)`, `(?+1)` and `(?-1)`.
    Number(usize),
    /// `(?&name)` and `(?P>name)`.
    Name(String),
}

/// Whether the name is one of the verbs of the options, the ones that the
/// official binary takes only at the start of the pattern or behind another
/// verb of the options.
fn is_a_verb_of_the_options(name: &str) -> bool {
    matches!(
        name,
        "CR" | "LF"
            | "CRLF"
            | "ANYCRLF"
            | "ANY"
            | "BSR_UNICODE"
            | "BSR_ANYCRLF"
            | "UCP"
            | "NO_START_OPT"
    )
}

/// The scan that answers the compile errors of PCRE.
///
/// The scan reads the pattern the way PCRE reads it -- one item at a time,
/// from the left to the right -- and it answers the first error it meets.
/// The references are kept and checked when the whole pattern was read,
/// because PCRE checks them against the groups of the whole pattern.
struct Checker<'a> {
    chars: Vec<char>,
    /// The offset of every character, in the units of the UTF-16 text.
    offsets: Vec<usize>,
    /// The offset of the end of the pattern.
    end: usize,
    /// Where the scan is.
    at: usize,
    /// The groups that are open, and the whole pattern at the bottom.
    frames: Vec<Frame>,
    /// The capturing groups met so far.
    groups: usize,
    /// The names of the groups, with the group number and delimiter offset of each.
    names: Vec<(String, usize, usize)>,
    /// The references to check when the whole pattern was read.
    references: Vec<Reference>,
    /// Whether a quantifier may follow the item that was read last.
    quantifiable: bool,
    /// Whether nothing but the verbs of the options was read so far.
    only_option_verbs: bool,
    /// The error of a conditional group that holds more than two branches:
    /// the official binary answers it after the references were checked.
    deferred: Option<String>,
    /// The calls that were read inside the body of a lookbehind.
    lookbehind_calls: Vec<Reference>,
    /// The bodies of the lookbehinds that are open.
    the_open_bodies: Vec<TheBodyOfTheLookbehind>,
    /// The lookbehinds whose message is answered when the whole pattern was
    /// read.
    deferred_lookbehinds: Vec<TheDeferredLookbehind>,
    /// The width of each group that was closed: the name, the number and
    /// the width.
    the_widths_of_the_groups: Vec<(Option<String>, Option<usize>, TheWidth)>,
    /// Whether the last `\g` that was read is a call of a group.
    the_last_g_was_a_call: bool,
    /// Whether duplicate named capturing groups (`J` / `(?J)`) are allowed here.
    dupnames: bool,
    /// How `(?C...)` callout syntax is validated.
    callout_syntax: CalloutSyntax,
    /// Optional function-name predicate for v1 named callouts.
    known_callout_fn: Option<&'a dyn Fn(&str) -> bool>,
}

impl<'a> Checker<'a> {
    /// A checker over a pattern.
    fn new(
        pattern: &str,
        dupnames: bool,
        callout_syntax: CalloutSyntax,
        known_callout_fn: Option<&'a dyn Fn(&str) -> bool>,
    ) -> Self {
        let chars: Vec<char> = pattern.chars().collect();
        let mut offsets = Vec::with_capacity(chars.len());
        let mut end = 0usize;
        for character in &chars {
            offsets.push(end);
            // The official binary hands the text to PCRE in the UTF-16, so
            // the offsets count the units of it.
            end += if (*character as u32) >= 0x10000 { 2 } else { 1 };
        }
        Self {
            chars,
            offsets,
            end,
            at: 0,
            frames: vec![Frame::new(Some(0), None, false, false, 0)],
            groups: 0,
            names: Vec::new(),
            references: Vec::new(),
            quantifiable: false,
            only_option_verbs: true,
            deferred: None,
            lookbehind_calls: Vec::new(),
            the_open_bodies: Vec::new(),
            deferred_lookbehinds: Vec::new(),
            the_widths_of_the_groups: Vec::new(),
            the_last_g_was_a_call: false,
            dupnames,
            callout_syntax,
            known_callout_fn,
        }
    }

    /// A group is open.
    fn open_a_frame(
        &mut self,
        number: Option<usize>,
        name: Option<String>,
        zero_width: bool,
        conditional: bool,
    ) {
        let calls_at_open = self.lookbehind_calls.len();
        self.frames
            .push(Frame::new(number, name, zero_width, conditional, calls_at_open));
    }

    /// A lookbehind is open: the body of it is read like a group, and the
    /// branches of the body are the ones whose width the official binary
    /// asks about.
    fn open_a_lookbehind_frame(&mut self) {
        self.open_a_frame(None, None, true, false);
        if let Some(frame) = self.frames.last_mut() {
            frame.lookbehind = true;
        }
        self.the_open_bodies.push(TheBodyOfTheLookbehind::default());
    }

    /// A call of a group was read: its width is known only when the whole
    /// pattern was read, and the official binary answers the message of a
    /// lookbehind that holds one when the whole pattern was read.
    fn keep_a_call(&mut self, reference: Reference) {
        if self.frames.iter().any(|frame| frame.lookbehind) {
            self.lookbehind_calls.push(reference.clone());
        }
        self.references.push(reference);
    }

    /// The item that was read last takes this width, whatever the scan
    /// answered when it was read.
    fn the_item_takes(frame: &mut Frame, width: TheWidth) {
        if matches!(frame.width_before_the_atom, TheWidth::Call)
            && matches!(width, TheWidth::Variable)
        {
            frame.variable_after_a_call = true;
        }
        frame.the_atom = width;
        frame.width = frame.width_before_the_atom.and(width);
        if matches!(width, TheWidth::Call) {
            frame.holds_a_call = true;
        }
    }

    /// An item of this width was read.
    fn note_an_item(&mut self, width: TheWidth, is_a_group: bool) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        frame.width_before_the_atom = frame.width;
        frame.the_atom_is_a_group = is_a_group;
        Self::the_item_takes(frame, width);
    }

    /// The quantifier of the item that was read last.
    fn note_a_quantifier(&mut self, kind: TheQuantifier) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        let atom = frame.the_atom;
        let is_a_group = frame.the_atom_is_a_group;
        let mut variable_after_a_call = false;
        let quantified = match kind {
            TheQuantifier::Any => {
                if matches!(atom, TheWidth::Call) {
                    // The item is taken a number of times that is not one,
                    // whatever the width of the group that is called.
                    variable_after_a_call = true;
                    TheWidth::Call
                } else {
                    TheWidth::Variable
                }
            }
            TheQuantifier::Count(count) => match atom {
                TheWidth::Fixed(width) => {
                    if count == 0 && is_a_group {
                        // Measured on the binary of v1.1.37.02: a count of
                        // zero on a group is not of one length, where it is
                        // on a character.
                        TheWidth::Variable
                    } else {
                        TheWidth::Fixed(width.saturating_mul(count))
                    }
                }
                other => other,
            },
        };
        let before = frame.width_before_the_atom;
        if matches!(before, TheWidth::Call) && matches!(quantified, TheWidth::Variable) {
            variable_after_a_call = true;
        }
        frame.variable_after_a_call |= variable_after_a_call;
        frame.width = before.and(quantified);
        frame.the_atom = quantified;
        frame.the_atom_is_a_group = false;
    }

    /// The branch that was being read ended at `at`: a bar of a group, or
    /// the parenthesis that closes it.
    ///
    /// The official binary answers the message of a lookbehind whose branch
    /// is not of one length where that branch ends, so the scan answers it
    /// here when nothing in the body of the lookbehind asks for the whole
    /// pattern to be read first.
    fn the_branch_ends(&mut self, at: usize) -> Result<(), String> {
        let Some(frame) = self.frames.last_mut() else {
            return Ok(());
        };
        let state = frame.width;
        let is_the_body = frame.lookbehind;
        let variable_after_a_call = frame.variable_after_a_call;
        let holds_a_call = self.lookbehind_calls.len() > frame.calls_at_open;
        frame.widths.push(state);
        frame.width = TheWidth::Fixed(0);
        frame.width_before_the_atom = TheWidth::Fixed(0);
        frame.the_atom = TheWidth::Fixed(0);
        frame.the_atom_is_a_group = false;
        frame.variable_after_a_call = false;
        if !is_the_body || matches!(state, TheWidth::Fixed(_)) {
            return Ok(());
        }
        let offset = self.offset(at);
        if !holds_a_call {
            return Err(compile_error(25, offset));
        }
        // The width of a call is known only when the whole pattern was read:
        // the message is answered then.
        if let Some(body) = self.the_open_bodies.last_mut() {
            body.offenders
                .push((offset, state, variable_after_a_call));
        }
        Ok(())
    }

    /// The group that is open at `at` is closed.
    fn close_a_frame(&mut self, at: usize) -> Result<(), String> {
        let Some(frame) = self.frames.pop() else {
            return Ok(());
        };
        if let Some(prev) = frame.dupnames_before {
            self.dupnames = prev;
        }
        if let Some((_, max)) = frame.branch_reset {
            self.groups = max.max(self.groups);
        }
        if frame.conditional && frame.bars > 1 && self.deferred.is_none() {
            self.deferred = Some(compile_error(27, self.offset(at)));
        }
        // The branch that was being read ends here.
        let mut branches = frame.widths.clone();
        branches.push(frame.width);
        if frame.lookbehind {
            // The last branch of the body of a lookbehind ends at the
            // parenthesis that closes it.
            if !matches!(frame.width, TheWidth::Fixed(_)) {
                let offset = self.offset(at);
                let holds_a_call = self.lookbehind_calls.len() > frame.calls_at_open;
                if !holds_a_call {
                    return Err(compile_error(25, offset));
                }
                if let Some(mut body) = self.the_open_bodies.pop() {
                    body.offenders
                        .push((offset, frame.width, frame.variable_after_a_call));
                    let calls = self.lookbehind_calls[frame.calls_at_open..].to_vec();
                    self.lookbehind_calls.truncate(frame.calls_at_open);
                    self.deferred_lookbehinds.push(TheDeferredLookbehind {
                        calls,
                        offenders: body.offenders,
                    });
                }
            } else if let Some(body) = self.the_open_bodies.pop() {
                // A body that holds a call and whose branches are all of
                // one length still waits for the width of the call.
                let calls = self.lookbehind_calls[frame.calls_at_open..].to_vec();
                self.lookbehind_calls.truncate(frame.calls_at_open);
                if !calls.is_empty() {
                    self.deferred_lookbehinds.push(TheDeferredLookbehind {
                        calls,
                        offenders: body.offenders,
                    });
                }
            }
        } else if frame.zero_width {
            // The calls of an assertion take no part in the width of what is
            // around it.
            self.lookbehind_calls.truncate(frame.calls_at_open);
        }
        let whole = if frame.zero_width {
            TheWidth::Fixed(0)
        } else {
            the_width_of_the_branches(&branches)
        };
        if frame.number.is_some() || frame.name.is_some() {
            self.the_widths_of_the_groups
                .push((frame.name.clone(), frame.number, whole));
        }
        let Some(parent) = self.frames.last_mut() else {
            return Ok(());
        };
        parent.consumed_before = parent.consumed;
        let could_be_empty = frame.any_could_be_empty || !frame.consumed;
        parent.consumed = parent.consumed || (!frame.zero_width && !could_be_empty);
        // The group is the item that was read last.
        let before = parent.width;
        parent.width_before_the_atom = before;
        parent.the_atom_is_a_group = true;
        if matches!(before, TheWidth::Call) && matches!(whole, TheWidth::Variable) {
            parent.variable_after_a_call = true;
        }
        if !frame.zero_width {
            parent.holds_a_call |= frame.holds_a_call;
            if matches!(whole, TheWidth::Call) && frame.variable_after_a_call {
                parent.variable_after_a_call = true;
            }
        }
        Self::the_item_takes(parent, whole);
        Ok(())
    }

    /// The number of the group that a reference names, when the pattern
    /// holds it.
    fn the_number_of_the_reference(&self, reference: &Reference) -> Option<usize> {
        match reference {
            Reference::Group { number, .. } => {
                (*number >= 1 && *number <= self.groups).then_some(*number)
            }
            Reference::Relative { by, from, .. } => {
                let target = *from as i64 + *by;
                (target >= 1 && target <= self.groups as i64).then_some(target as usize)
            }
            Reference::Name { name, .. } => self
                .the_widths_of_the_groups
                .iter()
                .find(|(known, _, _)| known.as_deref() == Some(name.as_str()))
                .and_then(|(_, number, _)| *number),
        }
    }

    /// The width of the group that a reference names.
    fn the_width_of_the_reference(&self, reference: &Reference) -> Option<TheWidth> {
        let number = self.the_number_of_the_reference(reference)?;
        self.the_widths_of_the_groups
            .iter()
            .find(|(_, candidate, _)| *candidate == Some(number))
            .map(|(_, _, width)| *width)
    }

    /// The message of a lookbehind whose body is not of one length because
    /// of a call: the width of a call is known only when the whole pattern
    /// was read.
    fn the_message_of_the_lookbehinds(&self) -> Option<String> {
        // A call of a group that is not in the pattern is refused before
        // anything is said about the length.
        for body in &self.deferred_lookbehinds {
            for reference in &body.calls {
                if self.the_number_of_the_reference(reference).is_none() {
                    return Some(compile_error(15, the_offset_of_the_reference(reference)));
                }
            }
        }
        for body in &self.deferred_lookbehinds {
            let any_variable = body.calls.iter().any(|reference| {
                !matches!(
                    self.the_width_of_the_reference(reference),
                    Some(TheWidth::Fixed(_))
                )
            });
            for (offset, state, variable_after_a_call) in &body.offenders {
                if matches!(state, TheWidth::Variable) {
                    return Some(compile_error(25, *offset));
                }
                if *variable_after_a_call || any_variable {
                    return Some(compile_error(25, self.end));
                }
            }
        }
        None
    }

    /// An item that takes something.
    fn takes_something(&mut self) {
        if let Some(frame) = self.frames.last_mut() {
            frame.consumed_before = frame.consumed;
            frame.consumed = true;
        }
        self.note_an_item(TheWidth::Fixed(1), false);
    }

    /// An item that may take nothing.
    fn takes_nothing(&mut self) {
        if let Some(frame) = self.frames.last_mut() {
            frame.consumed_before = frame.consumed;
        }
        self.note_an_item(TheWidth::Fixed(0), false);
    }

    /// The quantifier of the item that was read last: the ones that may be
    /// absent leave the branch as it was before the item.
    fn the_quantifier_of(&mut self, least: u64) {
        if least == 0
            && let Some(frame) = self.frames.last_mut()
        {
            frame.consumed = frame.consumed_before;
        }
    }

    /// Whether the item that starts at `at` is a verb of the options.
    fn holds_an_option_verb_at(&self, at: usize) -> bool {
        if self.character_at(at) != Some('(') || self.character_at(at + 1) != Some('*') {
            return false;
        }
        let mut scan = at + 2;
        while let Some(character) = self.character_at(scan) {
            if character == ')' {
                break;
            }
            scan += 1;
        }
        if self.character_at(scan) != Some(')') {
            return false;
        }
        let name: String = self.chars[at + 2..scan].iter().collect();
        is_a_verb_of_the_options(&name)
    }

    /// Refuse a call of a group that is open and that the pattern could
    /// reach again without taking anything: the recursion would loop.
    fn refuse_a_call_that_could_loop(
        &self,
        target: &TheTargetOfTheCall,
        offset: usize,
    ) -> Result<(), String> {
        for (index, frame) in self.frames.iter().enumerate() {
            let holds = match target {
                TheTargetOfTheCall::Number(number) => frame.number == Some(*number),
                // The case of the letters is a part of the name: a call
                // whose name only differs in the case is not a call of the
                // group that is open.
                TheTargetOfTheCall::Name(name) => frame.name.as_deref() == Some(name.as_str()),
            };
            if !holds {
                continue;
            }
            if self.frames[index..].iter().all(|frame| !frame.consumed) {
                return Err(compile_error(40, offset));
            }
        }
        Ok(())
    }

    /// The offset of a place of the pattern.
    fn offset(&self, at: usize) -> usize {
        self.offsets.get(at).copied().unwrap_or(self.end)
    }

    /// The character at a place.
    fn character_at(&self, at: usize) -> Option<char> {
        self.chars.get(at).copied()
    }

    fn peek(&self) -> Option<char> {
        self.character_at(self.at)
    }

    /// Check the whole pattern.
    fn check(&mut self) -> Result<(), String> {
        while self.at < self.chars.len() {
            let before = self.at;
            match self.chars[self.at] {
                '(' => self.group()?,
                ')' => {
                    if self.frames.len() == 1 {
                        return Err(compile_error(22, self.offset(self.at)));
                    }
                    let at = self.at;
                    self.close_a_frame(at)?;
                    self.at += 1;
                    self.quantifiable = true;
                }
                '|' => {
                    let bar = self.at;
                    self.at += 1;
                    self.quantifiable = false;
                    self.the_branch_ends(bar)?;
                    if let Some(frame) = self.frames.last_mut() {
                        frame.any_could_be_empty |= !frame.consumed;
                        frame.consumed = false;
                        frame.consumed_before = false;
                        if frame.conditional {
                            frame.bars += 1;
                        }
                        if let Some((start, max)) = frame.branch_reset.as_mut() {
                            *max = (*max).max(self.groups);
                            self.groups = *start;
                        }
                    }
                }
                '[' => {
                    self.class()?;
                    self.takes_something();
                }
                '\\' => self.escape()?,
                '^' | '$' => {
                    self.at += 1;
                    self.quantifiable = false;
                    self.takes_nothing();
                }
                '*' | '+' | '?' => self.quantifier()?,
                '{' => self.counted_quantifier()?,
                _ => {
                    self.at += 1;
                    self.quantifiable = true;
                    self.takes_something();
                }
            }
            if !self.holds_an_option_verb_at(before) {
                self.only_option_verbs = false;
            }
        }
        if self.frames.len() > 1 {
            return Err(compile_error(14, self.end));
        }
        if let Some(message) = self.the_message_of_the_lookbehinds() {
            return Err(message);
        }
        self.check_the_references()?;
        match self.deferred.take() {
            Some(message) => Err(message),
            None => Ok(()),
        }
    }

    /// A quantifier of one character: `*`, `+` and `?`.
    fn quantifier(&mut self) -> Result<(), String> {
        if !self.quantifiable {
            return Err(compile_error(9, self.offset(self.at)));
        }
        let least = match self.chars[self.at] {
            '+' => 1,
            _ => 0,
        };
        self.at += 1;
        self.quantifier_suffix();
        self.quantifiable = false;
        self.the_quantifier_of(least);
        self.note_a_quantifier(TheQuantifier::Any);
        Ok(())
    }

    /// The lazy or the possessive suffix of a quantifier.
    fn quantifier_suffix(&mut self) {
        if matches!(self.peek(), Some('?') | Some('+')) {
            self.at += 1;
        }
    }

    /// A counted quantifier: `{n}`, `{n,}` and `{n,m}`.
    ///
    /// A brace that does not hold a count is a literal brace, the way PCRE
    /// reads it.
    fn counted_quantifier(&mut self) -> Result<(), String> {
        let start = self.at;
        let mut at = start + 1;
        let mut low = String::new();
        while let Some(character) = self.character_at(at) {
            if character.is_ascii_digit() {
                low.push(character);
                at += 1;
            } else {
                break;
            }
        }
        if low.is_empty() {
            self.at = start + 1;
            self.quantifiable = true;
            self.takes_something();
            return Ok(());
        }
        let mut high = String::new();
        let mut holds_a_comma = false;
        if self.character_at(at) == Some(',') {
            holds_a_comma = true;
            at += 1;
            while let Some(character) = self.character_at(at) {
                if character.is_ascii_digit() {
                    high.push(character);
                    at += 1;
                } else {
                    break;
                }
            }
        }
        if self.character_at(at) != Some('}') {
            self.at = start + 1;
            self.quantifiable = true;
            self.takes_something();
            return Ok(());
        }
        let close = at;
        let offset = self.offset(close);
        let low_number = low.parse::<u64>().unwrap_or(u64::MAX);
        let high_number = high.parse::<u64>().unwrap_or(u64::MAX);
        // The counts of PCRE are the ones of sixteen bits.
        if low_number > 65535 || (!high.is_empty() && high_number > 65535) {
            return Err(compile_error(5, offset));
        }
        if !high.is_empty() && high_number < low_number {
            return Err(compile_error(4, offset));
        }
        if !self.quantifiable {
            return Err(compile_error(9, offset));
        }
        self.at = close + 1;
        self.quantifier_suffix();
        self.quantifiable = false;
        self.the_quantifier_of(low_number);
        // The item is taken exactly `n` times only when the count is one
        // number: `{n}` and `{n,n}`.
        let kind = if !holds_a_comma || (!high.is_empty() && high_number == low_number) {
            TheQuantifier::Count(low_number as usize)
        } else {
            TheQuantifier::Any
        };
        self.note_a_quantifier(kind);
        Ok(())
    }

    /// A character class: `[abc]`, `[^a-z]`, `[\d]`.
    fn class(&mut self) -> Result<(), String> {
        let open = self.at;
        // A POSIX class that is not inside a class is refused.
        if self.holds_a_posix_class(open) {
            return Err(compile_error(13, self.offset(open)));
        }
        self.at += 1;
        if self.peek() == Some('^') {
            self.at += 1;
        }
        let mut first = true;
        loop {
            let Some(character) = self.peek() else {
                return Err(compile_error(6, self.end));
            };
            if character == ']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            // A POSIX class inside the class: `[:alpha:]`.
            if character == '[' && self.holds_a_posix_class(self.at) {
                let name_at = self.at + 2;
                let close = self.the_close_of_the_posix_name(self.at);
                let name: String = self.chars[name_at..close].iter().collect();
                let known = name.strip_prefix('^').unwrap_or(name.as_str());
                if !is_a_posix_name(known) {
                    return Err(compile_error(30, self.offset(name_at)));
                }
                self.at = close + 2;
                continue;
            }
            let low = self.class_item()?;
            // A range: `a-z`. The order of a range that holds a class of
            // its own at one of the ends is not asked, and a POSIX class
            // at the second end is refused.
            if self.peek() == Some('-')
                && self.character_at(self.at + 1).is_some()
                && self.character_at(self.at + 1) != Some(']')
            {
                self.at += 1;
                let high_at = self.at;
                if self.holds_a_posix_class(high_at) {
                    // The offset is the last character of the second end.
                    return Err(compile_error(8, self.offset(high_at)));
                }
                let high = self.class_item()?;
                if let (Some(low), Some(high)) = (low, high)
                    && high < low
                {
                    // The offset is the last character of the second end.
                    return Err(compile_error(8, self.offset(self.at - 1)));
                }
            }
        }
        self.quantifiable = true;
        Ok(())
    }

    /// Whether a POSIX class sits at a place: `[:name:]`.
    fn holds_a_posix_class(&self, at: usize) -> bool {
        if self.character_at(at + 1) != Some(':') {
            return false;
        }
        let close = self.the_close_of_the_posix_name(at);
        self.character_at(close) == Some(':') && self.character_at(close + 1) == Some(']')
    }

    /// The place of the `:` that closes the name of the POSIX class that
    /// sits at a place.
    fn the_close_of_the_posix_name(&self, at: usize) -> usize {
        let mut scan = at + 2;
        while let Some(character) = self.character_at(scan) {
            if character.is_alphanumeric() || character == '_' || character == '^' {
                scan += 1;
            } else {
                break;
            }
        }
        scan
    }

    /// One item of a class: the character when the item is one character,
    /// and `None` when it is a class of its own.
    fn class_item(&mut self) -> Result<Option<char>, String> {
        let Some(character) = self.peek() else {
            return Err(compile_error(6, self.end));
        };
        self.at += 1;
        if character != '\\' {
            return Ok(Some(character));
        }
        let Some(escaped) = self.peek() else {
            return Err(compile_error(1, self.end));
        };
        match escaped {
            'Q' => {
                self.at += 1;
                while let Some(literal) = self.peek() {
                    if literal == '\\' && self.character_at(self.at + 1) == Some('E') {
                        self.at += 2;
                        break;
                    }
                    self.at += 1;
                }
                Ok(None)
            }
            'x' => {
                self.at += 1;
                self.hex_escape()
            }
            'p' | 'P' => {
                self.at += 1;
                self.property_escape()?;
                Ok(None)
            }
            'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'v' | 'V' => {
                self.at += 1;
                Ok(None)
            }
            _ => {
                self.at += 1;
                Ok(Some(escaped))
            }
        }
    }

    /// An escape outside a class.
    fn escape(&mut self) -> Result<(), String> {
        let backslash = self.at;
        self.at += 1;
        let Some(character) = self.peek() else {
            return Err(compile_error(1, self.end));
        };
        self.at += 1;
        match character {
            'Q' => {
                let mut count = 0usize;
                while let Some(literal) = self.peek() {
                    if literal == '\\' && self.character_at(self.at + 1) == Some('E') {
                        self.at += 2;
                        break;
                    }
                    self.at += 1;
                    count += 1;
                }
                self.quantifiable = count > 0;
                if count > 0 {
                    self.takes_something();
                } else {
                    self.takes_nothing();
                }
                // The literals of a quoted run are one item of that width.
                if let Some(frame) = self.frames.last_mut() {
                    Self::the_item_takes(frame, TheWidth::Fixed(count));
                }
            }
            'x' => {
                self.hex_escape()?;
                self.quantifiable = true;
                self.takes_something();
            }
            'p' | 'P' => {
                self.property_escape()?;
                self.quantifiable = true;
                self.takes_something();
            }
            'k' => {
                let close = match self.peek() {
                    Some('<') => Some('>'),
                    Some('\'') => Some('\''),
                    Some('{') => Some('}'),
                    _ => None,
                };
                let Some(close) = close else {
                    return Err(compile_error(69, self.end));
                };
                self.at += 1;
                let (name, delimiter) = self.reference_name(close)?;
                self.references.push(Reference::Name {
                    name,
                    offset: self.offset(delimiter),
                });
                self.quantifiable = true;
                self.takes_nothing();
                // A backreference is not of one length.
                if let Some(frame) = self.frames.last_mut() {
                    Self::the_item_takes(frame, TheWidth::Variable);
                }
            }
            'g' => {
                let result = self.g_escape(backslash);
                self.takes_nothing();
                result?;
                // Measured on the binary of v1.1.37.02: the `\g<...>` and
                // the `\g'...'` call a group, and the `\g{...}`, the `\g1`
                // and the `\g-1` are backreferences.
                if let Some(frame) = self.frames.last_mut() {
                    let width = if self.the_last_g_was_a_call {
                        TheWidth::Call
                    } else {
                        TheWidth::Variable
                    };
                    Self::the_item_takes(frame, width);
                }
            }
            '1'..='9' => {
                // A number of more than one digit is a backreference when
                // the group is there, and an octal escape when it is not:
                // the official binary takes both. The message of a number
                // of one digit that is not there carries the end of the
                // pattern.
                let start = self.at - 1;
                let mut at = self.at;
                while let Some(digit) = self.character_at(at) {
                    if digit.is_ascii_digit() {
                        at += 1;
                    } else {
                        break;
                    }
                }
                self.at = at;
                let one_digit = at - start == 1;
                if one_digit {
                    self.references.push(Reference::Group {
                        number: (character as usize) - ('0' as usize),
                        offset: self.end,
                        zero_offset: self.end,
                    });
                }
                self.quantifiable = true;
                self.takes_nothing();
                // Measured on the binary of v1.1.37.02: the `\1` inside a
                // lookbehind is not of one length, where the `\12` of a
                // pattern that holds no group 12 is an octal escape.
                if let Some(frame) = self.frames.last_mut() {
                    let width = if one_digit {
                        TheWidth::Variable
                    } else {
                        TheWidth::Fixed(1)
                    };
                    Self::the_item_takes(frame, width);
                }
            }
            // The assertions do not take a quantifier.
            'b' | 'B' | 'A' | 'z' | 'Z' | 'G' | 'K' => {
                self.quantifiable = false;
                self.takes_nothing();
                if character == 'K'
                    && let Some(frame) = self.frames.last_mut()
                {
                    Self::the_item_takes(frame, TheWidth::Fixed(0));
                }
            }
            // Measured on the binary of v1.1.37.02: the `\R` takes one or
            // two characters, so it is not of one length.
            'R' => {
                self.quantifiable = true;
                self.takes_something();
                if let Some(frame) = self.frames.last_mut() {
                    Self::the_item_takes(frame, TheWidth::Variable);
                }
            }
            _ => {
                self.quantifiable = true;
                self.takes_something();
            }
        }
        Ok(())
    }

    /// The escape `\g`: `\g{1}`, `\g{-1}`, `\g{name}`, `\g<name>`,
    /// `\g'name'`, `\g1` and `\g-1`.
    ///
    /// The offsets of the messages are the ones that the official binary
    /// answers: the end of the pattern for a number that is not there, the
    /// last digit of a relative number that is written plainly, and the
    /// delimiter of the name of a group that is not there.
    fn g_escape(&mut self, backslash: usize) -> Result<(), String> {
        let open = self.at;
        self.the_last_g_was_a_call = false;
        let close = match self.peek() {
            Some('{') => Some('}'),
            Some('<') => Some('>'),
            Some('\'') => Some('\''),
            _ => None,
        };
        let Some(close) = close else {
            if self.peek() == Some('+') {
                // `\g+1` is not a number: the official binary reads it as
                // the group zero.
                return Err(compile_error(58, self.offset(backslash + 1)));
            }
            let sign = if self.peek() == Some('-') {
                self.at += 1;
                Some(-1i64)
            } else {
                None
            };
            let mut digits = String::new();
            while let Some(character) = self.peek() {
                if character.is_ascii_digit() {
                    digits.push(character);
                    self.at += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                // `\g` with nothing after it is the group zero.
                if sign.is_none() && self.peek().is_none() {
                    return Err(compile_error(58, self.offset(backslash + 1)));
                }
                return Err(compile_error(57, self.offset(self.at)));
            }
            let last_digit = self.at - 1;
            let number: i64 = digits.parse().unwrap_or(i64::MAX);
            match sign {
                Some(sign) => self.references.push(Reference::Relative {
                    by: sign.saturating_mul(number),
                    from: self.groups,
                    offset: self.offset(last_digit),
                    zero_offset: self.offset(last_digit),
                }),
                None => self.references.push(Reference::Group {
                    number: number as usize,
                    offset: self.end,
                    zero_offset: self.offset(last_digit),
                }),
            }
            self.quantifiable = true;
            return Ok(());
        };
        self.at += 1;
        // Measured on the binary of v1.1.37.02: the `\g<...>` and the
        // `\g'...'` call a group, and the `\g{...}` is a backreference.
        let is_a_call = matches!(close, '>' | '\'');
        self.the_last_g_was_a_call = is_a_call;
        let mut inner = String::new();
        loop {
            match self.character_at(self.at) {
                Some(character) if character == close => break,
                Some(character)
                    if character.is_ascii_alphanumeric()
                        || character == '_'
                        || character == '-'
                        || character == '+' =>
                {
                    inner.push(character);
                    self.at += 1;
                }
                Some(_) => return Err(compile_error(42, self.offset(self.at))),
                None => return Err(compile_error(57, self.offset(self.at))),
            }
        }
        let delimiter = self.at;
        self.at += 1;
        let delimiter_offset = self.offset(delimiter);
        if inner.is_empty() {
            // `\g{}` is the group zero.
            return Err(compile_error(58, delimiter_offset));
        }
        if inner.starts_with('+') {
            // The official binary does not take a `+` in the braces.
            return Err(compile_error(62, self.offset(open + 1)));
        }
        let (sign, rest) = match inner.strip_prefix('-') {
            Some(rest) => (Some(-1i64), rest),
            None => (None, inner.as_str()),
        };
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            let number: i64 = rest.parse().unwrap_or(i64::MAX);
            // Measured on the binary of v1.1.37.02: the message of a call
            // that is not in the pattern carries the delimiter of the call,
            // where the one of a backreference carries the end of the
            // pattern.  A relative reference always carries its delimiter.
            let reference = match sign {
                Some(sign) => Reference::Relative {
                    by: sign.saturating_mul(number),
                    from: self.groups,
                    offset: delimiter_offset,
                    zero_offset: delimiter_offset,
                },
                None => Reference::Group {
                    number: number as usize,
                    offset: if is_a_call {
                        delimiter_offset
                    } else {
                        self.end
                    },
                    zero_offset: delimiter_offset,
                },
            };
            if is_a_call {
                self.keep_a_call(reference);
            } else {
                self.references.push(reference);
            }
            self.quantifiable = true;
            return Ok(());
        }
        if sign.is_some() {
            return Err(compile_error(57, delimiter_offset));
        }
        let reference = Reference::Name {
            name: inner,
            offset: delimiter_offset,
        };
        if is_a_call {
            self.keep_a_call(reference);
        } else {
            self.references.push(reference);
        }
        self.quantifiable = true;
        Ok(())
    }

    /// The escape `\x`, `\x41` and `\x{41}`.
    ///
    /// A `\x` that holds no hexadecimal digits is taken by the official
    /// binary, and it matches nothing.
    fn hex_escape(&mut self) -> Result<Option<char>, String> {
        let x_at = self.at - 1;
        if self.peek() == Some('{') {
            let mut scan = self.at + 1;
            let mut digits = String::new();
            while let Some(character) = self.character_at(scan) {
                if character.is_ascii_hexdigit() {
                    digits.push(character);
                    scan += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                return Ok(None);
            }
            let value = u32::from_str_radix(&digits, 16);
            let closed = self.character_at(scan) == Some('}');
            let too_large = match value {
                Ok(value) => value > 0x10FFFF,
                Err(_) => true,
            };
            let surrogate = matches!(value, Ok(value) if (0xD800..=0xDFFF).contains(&value));
            if too_large || surrogate {
                // The offset is the brace when there is one, and the `x`
                // when the value is not closed.
                let offset = if closed {
                    self.offset(scan)
                } else {
                    self.offset(x_at)
                };
                return Err(compile_error(if too_large { 34 } else { 73 }, offset));
            }
            if !closed {
                return Ok(None);
            }
            self.at = scan + 1;
            return Ok(value.ok().and_then(char::from_u32));
        }
        let mut digits = String::new();
        for _ in 0..2 {
            match self.peek() {
                Some(character) if character.is_ascii_hexdigit() => {
                    digits.push(character);
                    self.at += 1;
                }
                _ => break,
            }
        }
        if digits.is_empty() {
            return Ok(None);
        }
        Ok(u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32))
    }

    /// The escape `\p{...}`, `\P{...}`, `\pL` and `\PL`.
    fn property_escape(&mut self) -> Result<(), String> {
        match self.peek() {
            Some('{') => {
                let mut scan = self.at + 1;
                let mut name = String::new();
                loop {
                    match self.character_at(scan) {
                        Some('}') => break,
                        Some(character) if is_a_property_character(character) => {
                            name.push(character);
                            scan += 1;
                        }
                        _ => return Err(compile_error(46, self.offset(scan + 1))),
                    }
                }
                let close = scan;
                self.at = close + 1;
                if !is_a_property_name(&name) {
                    return Err(compile_error(47, self.offset(close)));
                }
                Ok(())
            }
            Some(character) => {
                let at = self.at;
                self.at += 1;
                if !is_a_single_property(character) {
                    return Err(compile_error(47, self.offset(at)));
                }
                Ok(())
            }
            None => Err(compile_error(46, self.end)),
        }
    }

    /// A group: the plain one, the ones that do not capture, the named
    /// ones, the look-around, the comment, the verb and the call.
    fn group(&mut self) -> Result<(), String> {
        self.at += 1;
        self.quantifiable = false;
        match self.peek() {
            Some('*') => {
                // A verb, unless the star is a quantifier with nothing
                // before it: `(*)` is refused as a quantifier.
                if self.character_at(self.at + 1) == Some(')') {
                    self.open_a_frame(None, None, false, false);
                    return Ok(());
                }
                self.verb()
            }
            Some('?') => {
                self.at += 1;
                self.question_group()
            }
            _ => {
                self.groups += 1;
                self.open_a_frame(Some(self.groups), None, false, false);
                Ok(())
            }
        }
    }

    /// The group that a `(?` opens.
    fn question_group(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(':') | Some('>') => {
                self.at += 1;
                self.open_a_frame(None, None, false, false);
                Ok(())
            }
            Some('|') => {
                self.at += 1;
                self.open_a_frame(None, None, false, false);
                if let Some(frame) = self.frames.last_mut() {
                    frame.branch_reset = Some((self.groups, self.groups));
                }
                Ok(())
            }
            Some('=') | Some('!') => {
                self.at += 1;
                self.open_a_frame(None, None, true, false);
                Ok(())
            }
            Some('<') => {
                self.at += 1;
                match self.peek() {
                    Some('=') | Some('!') => {
                        self.at += 1;
                        self.open_a_lookbehind_frame();
                        Ok(())
                    }
                    Some(character) if is_a_name_character(character) => {
                        let (name, delimiter) = self.group_name('>')?;
                        self.groups += 1;
                        self.register_a_name(name.clone(), self.groups, delimiter)?;
                        self.open_a_frame(Some(self.groups), Some(name), false, false);
                        Ok(())
                    }
                    other => {
                        let offset = match other {
                            Some(_) => self.offset(self.at),
                            None => self.end,
                        };
                        Err(compile_error(24, offset))
                    }
                }
            }
            Some('\'') => {
                self.at += 1;
                let (name, delimiter) = self.group_name('\'')?;
                self.groups += 1;
                self.register_a_name(name.clone(), self.groups, delimiter)?;
                self.open_a_frame(Some(self.groups), Some(name), false, false);
                Ok(())
            }
            Some('P') => {
                self.at += 1;
                match self.peek() {
                    Some('<') => {
                        self.at += 1;
                        let (name, delimiter) = self.group_name('>')?;
                        self.groups += 1;
                        self.register_a_name(name.clone(), self.groups, delimiter)?;
                        self.open_a_frame(Some(self.groups), Some(name), false, false);
                        Ok(())
                    }
                    Some('=') => {
                        self.at += 1;
                        let (name, delimiter) = self.reference_name(')')?;
                        self.references.push(Reference::Name {
                            name,
                            offset: self.offset(delimiter),
                        });
                        self.quantifiable = true;
                        self.takes_nothing();
                        // A backreference is not of one length.
                        if let Some(frame) = self.frames.last_mut() {
                            Self::the_item_takes(frame, TheWidth::Variable);
                        }
                        Ok(())
                    }
                    Some('>') => {
                        self.at += 1;
                        let (name, delimiter) = self.reference_name(')')?;
                        self.refuse_a_call_that_could_loop(
                            &TheTargetOfTheCall::Name(name.clone()),
                            self.offset(delimiter),
                        )?;
                        self.keep_a_call(Reference::Name {
                            name,
                            offset: self.offset(delimiter),
                        });
                        self.quantifiable = true;
                        self.takes_nothing();
                        if let Some(frame) = self.frames.last_mut() {
                            Self::the_item_takes(frame, TheWidth::Call);
                        }
                        Ok(())
                    }
                    other => {
                        let offset = match other {
                            Some(_) => self.offset(self.at),
                            None => self.end,
                        };
                        Err(compile_error(41, offset))
                    }
                }
            }
            Some('#') => self.comment(),
            Some('(') => {
                // A conditional: `(?(1)then|else)`, `(?(name)then|else)`,
                // `(?(DEFINE)...)` and `(?(?=...)then|else)`.
                self.at += 1;
                self.open_a_frame(None, None, false, true);
                if self.peek() == Some('?') {
                    // The look-around of the condition is a group of its own.
                    self.at += 1;
                    match self.peek() {
                        Some('=') | Some('!') => {
                            self.at += 1;
                            self.open_a_frame(None, None, true, false);
                            Ok(())
                        }
                        Some('<') => {
                            self.at += 1;
                            if matches!(self.peek(), Some('=') | Some('!')) {
                                self.at += 1;
                                self.open_a_lookbehind_frame();
                                return Ok(());
                            }
                            Err(compile_error(24, self.offset(self.at)))
                        }
                        _ => Err(compile_error(12, self.offset(self.at))),
                    }
                } else {
                    self.condition()
                }
            }
            Some('C') => self.callout(),
            Some('R') => {
                self.at += 1;
                match self.peek() {
                    Some(')') => {
                        let offset = self.offset(self.at);
                        self.at += 1;
                        self.refuse_a_call_that_could_loop(
                            &TheTargetOfTheCall::Number(0),
                            offset,
                        )?;
                        self.quantifiable = true;
                        self.takes_nothing();
                        if let Some(frame) = self.frames.last_mut() {
                            Self::the_item_takes(frame, TheWidth::Call);
                        }
                        Ok(())
                    }
                    _ => Err(compile_error(29, self.offset(self.at))),
                }
            }
            Some('&') => {
                self.at += 1;
                let (name, delimiter) = self.reference_name(')')?;
                self.refuse_a_call_that_could_loop(
                    &TheTargetOfTheCall::Name(name.clone()),
                    self.offset(delimiter),
                )?;
                self.keep_a_call(Reference::Name {
                    name,
                    offset: self.offset(delimiter),
                });
                self.quantifiable = true;
                self.takes_nothing();
                if let Some(frame) = self.frames.last_mut() {
                    Self::the_item_takes(frame, TheWidth::Call);
                }
                Ok(())
            }
            Some(character) if character.is_ascii_digit() => self.numbered_call(None),
            Some('+') => {
                if matches!(self.character_at(self.at + 1), Some(digit) if digit.is_ascii_digit())
                {
                    self.numbered_call(Some(1))
                } else {
                    self.flags()
                }
            }
            Some('-') => {
                if matches!(self.character_at(self.at + 1), Some(digit) if digit.is_ascii_digit())
                {
                    self.numbered_call(Some(-1))
                } else {
                    self.flags()
                }
            }
            _ => self.flags(),
        }
    }

    /// A callout: `(?C)`, `(?C1)`, `(?C:fn)`, `(?C1:fn)`, `(?Cfn)`.
    ///
    /// The offset of the message is the place of the parenthesis that closes
    /// it, or the end of the pattern when there is none.
    fn callout(&mut self) -> Result<(), String> {
        let mut scan = self.at + 1;
        while matches!(self.character_at(scan), Some(digit) if digit.is_ascii_digit()) {
            scan += 1;
        }
        if self.character_at(scan) == Some(')') {
            self.at = scan + 1;
            self.quantifiable = false;
            self.takes_nothing();
            return Ok(());
        }
        let mut stop = scan;
        while let Some(character) = self.character_at(stop) {
            if character == ')' {
                break;
            }
            stop += 1;
        }
        if self.character_at(stop) == Some(')') {
            let inner: String = self.chars[self.at + 1..stop].iter().collect();
            let accepted = match self.callout_syntax {
                CalloutSyntax::PcreOnly => false,
                CalloutSyntax::AhkV2 => true,
                CalloutSyntax::AhkV1 => {
                    if let Some(known) = self.known_callout_fn {
                        let spec = parse_callout_spec(&inner);
                        spec.name.as_deref().is_some_and(known)
                    } else {
                        false
                    }
                }
            };
            if accepted {
                self.at = stop + 1;
                self.quantifiable = false;
                self.takes_nothing();
                return Ok(());
            }
        }
        Err(compile_error(39, self.offset(stop)))
    }

    /// A comment: `(?#...)`.
    fn comment(&mut self) -> Result<(), String> {
        self.at += 1;
        while let Some(character) = self.peek() {
            if character == ')' {
                self.at += 1;
                self.quantifiable = false;
                self.takes_nothing();
                return Ok(());
            }
            self.at += 1;
        }
        Err(compile_error(18, self.end))
    }

    /// The flags of an inline group: `(?i)`, `(?im:...)` and `(?-i)`.
    fn flags(&mut self) -> Result<(), String> {
        let mut scan = self.at;
        let mut next_dupnames = self.dupnames;
        let mut negated = false;
        while let Some(character) = self.character_at(scan) {
            match character {
                '-' => {
                    negated = true;
                    scan += 1;
                }
                'J' => {
                    next_dupnames = !negated;
                    scan += 1;
                }
                'i' | 'm' | 's' | 'x' | 'U' => {
                    scan += 1;
                }
                _ => break,
            }
        }
        match self.character_at(scan) {
            Some(')') => {
                self.dupnames = next_dupnames;
                self.at = scan + 1;
                self.quantifiable = false;
                self.takes_nothing();
                Ok(())
            }
            Some(':') => {
                let prev_dupnames = self.dupnames;
                self.dupnames = next_dupnames;
                self.at = scan + 1;
                self.open_a_frame(None, None, false, false);
                if let Some(frame) = self.frames.last_mut() {
                    frame.dupnames_before = Some(prev_dupnames);
                }
                Ok(())
            }
            _ => Err(compile_error(12, self.offset(scan))),
        }
    }

    /// A call of a group by its number: `(?1)`, `(?+1)` and `(?-1)`.
    fn numbered_call(&mut self, sign: Option<i64>) -> Result<(), String> {
        if sign.is_some() {
            self.at += 1;
        }
        let mut digits = String::new();
        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                digits.push(character);
                self.at += 1;
            } else {
                break;
            }
        }
        if self.peek() != Some(')') {
            return Err(compile_error(29, self.offset(self.at)));
        }
        let offset = self.offset(self.at);
        self.at += 1;
        let number: i64 = digits.parse().unwrap_or(i64::MAX);
        match sign {
            None => {
                if number == 0 {
                    // `(?0)` is the recursion of the whole pattern (same as `(?R)`).
                    self.refuse_a_call_that_could_loop(
                        &TheTargetOfTheCall::Number(0),
                        offset,
                    )?;
                    self.quantifiable = true;
                    self.takes_nothing();
                    if let Some(frame) = self.frames.last_mut() {
                        Self::the_item_takes(frame, TheWidth::Call);
                    }
                    return Ok(());
                }
                self.refuse_a_call_that_could_loop(
                    &TheTargetOfTheCall::Number(number as usize),
                    offset,
                )?;
                self.keep_a_call(Reference::Group {
                    number: number as usize,
                    offset,
                    zero_offset: offset,
                });
            }
            Some(sign) => {
                if number == 0 {
                    return Err(compile_error(58, offset));
                }
                // The one that counts forward names the group that is `N`
                // places after the groups met so far, and the one that
                // counts back names the group that was closed last.
                let target = if sign > 0 {
                    self.groups as i64 + number
                } else {
                    self.groups as i64 + 1 - number
                };
                if target >= 1 {
                    self.refuse_a_call_that_could_loop(
                        &TheTargetOfTheCall::Number(target as usize),
                        offset,
                    )?;
                }
                self.keep_a_call(Reference::Relative {
                    by: sign.saturating_mul(number),
                    from: self.groups,
                    offset,
                    zero_offset: offset,
                });
            }
        }
        self.quantifiable = true;
        self.takes_nothing();
        if let Some(frame) = self.frames.last_mut() {
            Self::the_item_takes(frame, TheWidth::Call);
        }
        Ok(())
    }

    /// The condition of a conditional group: `(?(1)`, `(?(+1)`, `(?(name)`
    /// and `(?(DEFINE)`.
    ///
    /// The offset of the message of a condition that does not hold is the
    /// place after the parenthesis that closes it.
    fn condition(&mut self) -> Result<(), String> {
        let sign = match self.peek() {
            Some('+') => Some(1i64),
            Some('-') => Some(-1i64),
            _ => None,
        };
        if sign.is_some() {
            self.at += 1;
        }
        let mut inner = String::new();
        loop {
            match self.peek() {
                Some(')') => break,
                Some(character) if character.is_ascii_alphanumeric() || character == '_' => {
                    inner.push(character);
                    self.at += 1;
                }
                _ => return Err(compile_error(42, self.offset(self.at))),
            }
        }
        let offset = self.offset(self.at + 1);
        self.at += 1;
        if inner == "DEFINE" {
            return Ok(());
        }
        if inner.is_empty() {
            return Err(compile_error(62, offset));
        }
        // The conditions of the recursion: `(?(R)`, `(?(R1)` and `(?(R0)`.
        if sign.is_none() {
            if inner == "R" {
                return Ok(());
            }
            if let Some(rest) = inner.strip_prefix('R')
                && !rest.is_empty()
                && rest.chars().all(|c| c.is_ascii_digit())
            {
                return Ok(());
            }
        }
        if inner.chars().all(|c| c.is_ascii_digit()) {
            let number: i64 = inner.parse().unwrap_or(i64::MAX);
            match sign {
                Some(sign) => {
                    if number == 0 {
                        return Err(compile_error(58, offset));
                    }
                    self.references.push(Reference::Relative {
                        by: sign.saturating_mul(number),
                        from: self.groups,
                        offset,
                        zero_offset: offset,
                    });
                }
                None => {
                    if number == 0 {
                        return Err(compile_error(58, offset));
                    }
                    self.references.push(Reference::Group {
                        number: number as usize,
                        offset,
                        zero_offset: offset,
                    });
                }
            }
            return Ok(());
        }
        if sign.is_some() {
            return Err(compile_error(57, offset));
        }
        self.references.push(Reference::Name {
            name: inner,
            offset,
        });
        Ok(())
    }

    /// A backtracking control verb: `(*FAIL)`, `(*MARK:name)`, `(*:name)`
    /// and the ones that the engine does not carry.
    fn verb(&mut self) -> Result<(), String> {
        let name_at = self.at + 1;
        let mut scan = name_at;
        while let Some(character) = self.character_at(scan) {
            if character == ')' {
                break;
            }
            scan += 1;
        }
        let closed = scan < self.chars.len();
        let stop = if closed { self.offset(scan) } else { self.end };
        let name: String = self.chars[name_at..scan].iter().collect();
        // The verbs that the official binary knows and takes.
        let known = matches!(
            name.as_str(),
            "FAIL"
                | "F"
                | "ACCEPT"
                | "COMMIT"
                | "PRUNE"
                | "SKIP"
                | "THEN"
                | "UCP"
                | "CR"
                | "LF"
                | "CRLF"
                | "ANYCRLF"
                | "ANY"
                | "BSR_UNICODE"
                | "BSR_ANYCRLF"
                | "NO_START_OPT"
        ) || name.starts_with("SKIP:")
            || name.starts_with("THEN:")
            || name.starts_with(':')
            || (name.starts_with("MARK:") && name.len() > 5);
        if known && closed && (!is_a_verb_of_the_options(&name) || self.only_option_verbs) {
            self.at = scan + 1;
            self.quantifiable = false;
            self.takes_nothing();
            return Ok(());
        }
        if closed && (name == "MARK" || name == "MARK:") {
            return Err(compile_error(66, stop));
        }
        // The offset is the place where the reading of the name stopped.
        let offset = if name.starts_with("NO_") {
            self.offset(name_at + 2)
        } else if name.starts_with("NOTEMPTY_ATSTART") {
            self.offset(name_at + 8)
        } else if name.starts_with("LIMIT_") {
            self.offset(name_at + 5)
        } else if name.starts_with("BSR_") {
            self.offset(name_at + 3)
        } else {
            stop
        };
        Err(compile_error(60, offset))
    }

    /// The name of a group, up to the character that closes it.
    fn group_name(&mut self, close: char) -> Result<(String, usize), String> {
        let mut name = String::new();
        loop {
            match self.character_at(self.at) {
                Some(character) if character == close => {
                    let delimiter = self.at;
                    self.at += 1;
                    return Ok((name, delimiter));
                }
                Some(character) if is_a_name_character(character) => {
                    name.push(character);
                    self.at += 1;
                }
                _ => return Err(compile_error(42, self.offset(self.at))),
            }
        }
    }

    /// The name of a reference, up to the character that closes it.
    ///
    /// An empty name is refused with `62`, and a name that is not closed
    /// with `42`.
    fn reference_name(&mut self, close: char) -> Result<(String, usize), String> {
        let mut name = String::new();
        loop {
            match self.character_at(self.at) {
                Some(character) if character == close => {
                    if name.is_empty() {
                        return Err(compile_error(62, self.offset(self.at)));
                    }
                    let delimiter = self.at;
                    self.at += 1;
                    return Ok((name, delimiter));
                }
                Some(character) if is_a_name_character(character) => {
                    name.push(character);
                    self.at += 1;
                }
                _ => {
                    let offset = self.offset(self.at);
                    if name.is_empty() {
                        return Err(compile_error(62, offset));
                    }
                    return Err(compile_error(42, offset));
                }
            }
        }
    }

    /// Keep the name of a group, and refuse a name that is there already
    /// unless duplicate names (`J` / `(?J)`) are enabled or the name belongs to
    /// the exact same subpattern number inside a branch-reset group `(?|...)`.
    fn register_a_name(
        &mut self,
        name: String,
        group: usize,
        delimiter: usize,
    ) -> Result<(), String> {
        if let Some((existing, _, _)) = self
            .names
            .iter()
            .find(|(_, num, _)| *num == group)
        {
            if *existing != name {
                return Err(compile_error(65, self.offset(delimiter)));
            }
            return Ok(());
        }
        if !self.dupnames && self.names.iter().any(|(known, _, _)| *known == name) {
            return Err(compile_error(43, self.offset(delimiter)));
        }
        self.names.push((name, group, delimiter));
        Ok(())
    }

    /// Check the references against the groups of the whole pattern.
    ///
    /// The official binary answers the last reference that does not hold.
    fn check_the_references(&self) -> Result<(), String> {
        let total = self.groups;
        let mut failure: Option<String> = None;
        for reference in &self.references {
            let refused = match reference {
                Reference::Group {
                    number,
                    offset,
                    zero_offset,
                } => {
                    if *number == 0 {
                        Some(compile_error(58, *zero_offset))
                    } else if *number > total {
                        Some(compile_error(15, *offset))
                    } else {
                        None
                    }
                }
                Reference::Relative {
                    by,
                    from,
                    offset,
                    zero_offset,
                } => {
                    if *by == 0 {
                        Some(compile_error(58, *zero_offset))
                    } else {
                        let target = *from as i64 + *by;
                        if target < 0 || target > total as i64 {
                            Some(compile_error(15, *offset))
                        } else {
                            None
                        }
                    }
                }
                Reference::Name { name, offset } => {
                    // The case of the letters is a part of the name: the
                    // official binary refuses a reference whose name only
                    // differs in the case.
                    let found = self.names.iter().any(|(known, _, _)| known == name);
                    if found {
                        None
                    } else {
                        Some(compile_error(15, *offset))
                    }
                }
            };
            if refused.is_some() {
                failure = refused;
            }
        }
        match failure {
            Some(message) => Err(message),
            None => Ok(()),
        }
    }
}

/// Whether a character may sit in the name of a group or of a reference.
fn is_a_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Whether a character may sit in the name of a property.
fn is_a_property_character(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '&' | '^' | '=' | '-')
}

/// Whether a name is one of the POSIX classes.
fn is_a_posix_name(name: &str) -> bool {
    matches!(
        name,
        "alnum"
            | "alpha"
            | "ascii"
            | "blank"
            | "cntrl"
            | "digit"
            | "graph"
            | "lower"
            | "print"
            | "punct"
            | "space"
            | "upper"
            | "word"
            | "xdigit"
    )
}

/// Whether a letter names a property of one character: `\pL`.
fn is_a_single_property(character: char) -> bool {
    matches!(character, 'L' | 'M' | 'N' | 'P' | 'S' | 'Z' | 'C')
}

/// Whether a name is one of the properties of PCRE.
///
/// The categories, the scripts, the three names of PCRE (`Xan`, `Xps` and
/// `Xsp`), the `L&` and the `Xwd` are the ones of the Unicode 6.0.0, which
/// the module `unicode` answers. The `Any` is the property of every
/// character, which is the class of the engine and not a table.
fn is_a_property_name(name: &str) -> bool {
    let name = name.strip_prefix('^').unwrap_or(name);
    name == "Any" || unicode::is_a_name(name)
}

/// Parse the text inside `(?C...)` into a `CalloutSpec`.
fn parse_callout_spec(inner: &str) -> CalloutSpec {
    if inner.is_empty() {
        return CalloutSpec {
            number: 0,
            name: None,
        };
    }
    if inner.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = inner.parse::<u8>()
    {
        return CalloutSpec {
            number: n,
            name: None,
        };
    }
    if let Some((num_part, fn_part)) = inner.split_once(':') {
        let number = if num_part.is_empty() {
            Some(0u8)
        } else if num_part.chars().all(|c| c.is_ascii_digit()) {
            num_part.parse::<u8>().ok()
        } else {
            None
        };
        if let Some(number) = number {
            return CalloutSpec {
                number,
                name: Some(fn_part.to_string()),
            };
        }
    }
    CalloutSpec {
        number: 0,
        name: Some(inner.to_string()),
    }
}

/// Check a pattern the way PCRE compiles it, and answer the message of the
/// first error that it meets.
fn check_the_pattern_with_callouts(
    pattern: &str,
    dupnames: bool,
    callout_syntax: CalloutSyntax,
    known_callout_fn: Option<&dyn Fn(&str) -> bool>,
) -> Result<(), String> {
    Checker::new(pattern, dupnames, callout_syntax, known_callout_fn).check()
}

/// Put the branches of an alternation together.
///
/// Every branch of an alternation of more than one branch gets an
/// `Inst::Alt` in front of it: the alternative that follows waits on the
/// stack of the threads, and the thread that runs keeps the place it
/// entered, so that a `(*THEN)` that fails goes on with the alternative
/// that follows. The branch that is last has nothing to fall back on, so a
/// thread that dies there dies.
///
/// An alternation of one branch is not a group with alternatives: the
/// branch gets no `Inst::Alt`, and a `(*THEN)` that it holds passes out to
/// the group that holds it.
fn assemble(branches: Vec<Vec<Inst>>, next_group: &mut usize) -> Vec<Inst> {
    let group = if branches.len() > 1 {
        let group = *next_group;
        *next_group += 1;
        Some(group)
    } else {
        None
    };
    // The place of the alternative of each branch, and the place after the
    // last one.
    let mut places: Vec<usize> = Vec::with_capacity(branches.len());
    let mut at = 0usize;
    for branch in &branches {
        places.push(at);
        at += branch.len() + if group.is_some() { 2 } else { 1 };
    }
    let end = at;

    let mut program: Vec<Inst> = Vec::new();
    for (index, branch) in branches.iter().enumerate() {
        let base = program.len();
        let mut block = branch.clone();
        match group {
            Some(group) => {
                // The verbs that no group with alternatives holds yet
                // belong to this one.
                name_the_verbs_of_the_group(&mut block, group);
                program.push(Inst::Alt {
                    group,
                    alt: index,
                    first: base + 1,
                    second: places.get(index + 1).copied(),
                });
                program.extend(shift_block(&block, base + 1));
            }
            None => program.extend(shift_block(&block, base)),
        }
        program.push(Inst::Jmp(end));
    }
    program
}

/// Name the group that holds the verbs of a block that no group with more
/// than one alternative holds yet.
///
/// The block of an alternation is the innermost group with alternatives
/// that holds what is in it: a `(*THEN)`, and an atomic group whose body
/// holds a `(*THEN)`, are named here. The bodies of the assertions and of
/// the calls are patterns of their own, and the verbs that they hold are
/// named when those patterns are put together.
fn name_the_verbs_of_the_group(block: &mut [Inst], group: usize) {
    for instruction in block.iter_mut() {
        match instruction {
            Inst::Then { group: place } if place.is_none() => *place = Some(group),
            Inst::Atomic { group: place, .. } if place.is_none() => *place = Some(group),
            _ => {}
        }
    }
}

/// Copy a block of instructions, with the jumps inside it moved with it.
///
/// The jumps of a block are counted from the start of the block, so a
/// copy that goes somewhere else has to take its jumps along.
fn shift_block(block: &[Inst], offset: usize) -> Vec<Inst> {
    block
        .iter()
        .map(|instruction| {
            let mut instruction = instruction.clone();
            match &mut instruction {
                Inst::Split(first, second) => {
                    *first += offset;
                    *second += offset;
                }
                Inst::Alt {
                    first, second, ..
                } => {
                    *first += offset;
                    if let Some(second) = second {
                        *second += offset;
                    }
                }
                Inst::Jmp(target) => *target += offset,
                Inst::LoopCheck(target) => *target += offset,
                Inst::BranchOn { yes, no, .. } | Inst::BranchOnNamed { yes, no, .. } => {
                    *yes += offset;
                    *no += offset;
                }
                Inst::BranchOnLook { yes, no, .. } => {
                    *yes += offset;
                    *no += offset;
                }
                _ => {}
            }
            instruction
        })
        .collect()
}

const MAX_QUANTIFY_INST: usize = 65_536;

/// Apply a repetition to the instructions of an atom.
fn quantify(atom: &[Inst], low: u32, high: Option<u32>, greedy: bool) -> Result<Vec<Inst>, String> {
    let unit_len = atom.len().max(1);
    if (low as usize).saturating_mul(unit_len) > MAX_QUANTIFY_INST {
        return Err("regular expression is too large.".into());
    }
    if let Some(high) = high
        && (high as usize).saturating_mul(unit_len.saturating_add(1)) > MAX_QUANTIFY_INST
    {
        return Err("regular expression is too large.".into());
    }
    // The copies of the atom that the counts ask for.
    let mut program: Vec<Inst> = Vec::new();
    for _ in 0..low {
        let base = program.len();
        program.extend(shift_block(atom, base));
        if program.len() > MAX_QUANTIFY_INST {
            return Err("regular expression is too large.".into());
        }
    }
    match high {
        Some(high) => {
            // The copies that may or may not be there.
            for _ in low..high {
                let split = program.len();
                program.push(Inst::Split(0, 0));
                let body = program.len();
                program.extend(shift_block(atom, body));
                let end = program.len();
                if end > MAX_QUANTIFY_INST {
                    return Err("regular expression is too large.".into());
                }
                program[split] = if greedy {
                    Inst::Split(body, end)
                } else {
                    Inst::Split(end, body)
                };
            }
        }
        None => {
            // The rest, as many times as it takes. An iteration that took
            // nothing ends the repetition, so that an atom of a width of
            // zero does not run away.
            let split = program.len();
            program.push(Inst::Split(0, 0));
            let body = program.len();
            program.push(Inst::LoopMark);
            program.extend(shift_block(atom, body + 1));
            let check = program.len();
            program.push(Inst::LoopCheck(0));
            program.push(Inst::Jmp(split));
            let end = program.len();
            program[split] = if greedy {
                Inst::Split(body, end)
            } else {
                Inst::Split(end, body)
            };
            program[check] = Inst::LoopCheck(end);
        }
    }
    Ok(program)
}


/// The widths of the text that a program may match: the smallest and the
/// greatest, and `None` when a width is not known.
///
/// The official binary takes a lookbehind only when every way through its
/// body has the same width, so a body whose width is not known here is one
/// that the official binary refuses to compile.
fn the_widths_of(program: &[Inst]) -> Option<(usize, usize)> {
    let mut path: Vec<usize> = Vec::new();
    the_widths_from(program, 0, &mut path)
}

/// The widths of the text that the program matches from `pc` on.
fn the_widths_from(
    program: &[Inst],
    pc: usize,
    path: &mut Vec<usize>,
) -> Option<(usize, usize)> {
    if path.contains(&pc) || path.len() > 512 {
        // A way that comes back to a place it was at takes as many
        // characters as it likes.
        return None;
    }
    path.push(pc);
    let answer = match program.get(pc) {
        Some(Inst::Char(_)) | Some(Inst::Any) | Some(Inst::Class { .. }) => {
            the_widths_from(program, pc + 1, path).map(|(low, high)| (low + 1, high + 1))
        }
        Some(Inst::NewlineSeq) => {
            the_widths_from(program, pc + 1, path).map(|(low, high)| (low + 1, high + 2))
        }
        Some(Inst::Save(_))
        | Some(Inst::Mark(_))
        | Some(Inst::Callout { .. })
        | Some(Inst::ResetStart)
        | Some(Inst::LoopMark)
        | Some(Inst::AssertStart)
        | Some(Inst::AssertEnd)
        | Some(Inst::AssertBoundary(_))
        | Some(Inst::AssertStartOfSubject)
        | Some(Inst::AssertEndOfText)
        | Some(Inst::AssertEndOrFinalNewline)
        | Some(Inst::AssertFirstMatchPos)
        | Some(Inst::LookAround { .. })
        | Some(Inst::Prune)
        | Some(Inst::Skip)
        | Some(Inst::SkipNamed(_))
        | Some(Inst::Commit)
        | Some(Inst::Then { .. })
        | Some(Inst::SetOptions(_)) => the_widths_from(program, pc + 1, path),
        Some(Inst::Split(first, second)) => {
            let (first, second) = (*first, *second);
            let one = the_widths_from(program, first, path);
            both_widths(one, the_widths_from(program, second, path))
        }
        Some(Inst::Alt { first, second, .. }) => {
            let (first, second) = (*first, *second);
            let one = the_widths_from(program, first, path);
            match second {
                Some(second) => both_widths(one, the_widths_from(program, second, path)),
                None => one,
            }
        }
        Some(Inst::Jmp(target)) => the_widths_from(program, *target, path),
        Some(Inst::LoopCheck(exit)) => {
            let exit = *exit;
            let one = the_widths_from(program, exit, path);
            both_widths(one, the_widths_from(program, pc + 1, path))
        }
        Some(Inst::Atomic { sub, .. }) => {
            let inner = the_widths_of(&sub.program);
            match (inner, the_widths_from(program, pc + 1, path)) {
                (Some((inner_low, inner_high)), Some((low, high))) => {
                    Some((inner_low + low, inner_high + high))
                }
                _ => None,
            }
        }
        Some(Inst::BranchOn { yes, no, .. })
        | Some(Inst::BranchOnNamed { yes, no, .. })
        | Some(Inst::BranchOnLook { yes, no, .. }) => {
            let (yes, no) = (*yes, *no);
            let one = the_widths_from(program, yes, path);
            both_widths(one, the_widths_from(program, no, path))
        }
        // The pattern ends here, and it took nothing more.
        Some(Inst::Accept) | Some(Inst::Match) => Some((0, 0)),
        // What may take any number of characters, and what the engine does
        // not carry.
        Some(Inst::Backref(_))
        | Some(Inst::BackrefNamed(_))
        | Some(Inst::Call(_))
        | Some(Inst::CallNamed(_))
        | Some(Inst::Fail)
        | None => None,
    };
    path.pop();
    answer
}

/// The widths that two ways of a program have together.
fn both_widths(one: Option<(usize, usize)>, other: Option<(usize, usize)>) -> Option<(usize, usize)> {
    match (one, other) {
        (Some((one_low, one_high)), Some((other_low, other_high))) => {
            Some((one_low.min(other_low), one_high.max(other_high)))
        }
        _ => None,
    }
}

/// Whether the official binary tries a lookbehind whose body has to be
/// `width` wide: it tries the body only when the text behind the place is
/// at least as wide as the body, and the body is as wide as it asks for.
fn the_lookbehind_is_tried(widths: Option<(usize, usize)>, width: usize) -> bool {
    match widths {
        Some((low, high)) => width >= low && width <= high,
        None => false,
    }
}

/// The position of the first match, counting from one.
pub fn find(text: &str, pattern: &str) -> Result<Option<usize>, String> {
    let regex = Regex::new(pattern)?;
    Ok(regex.find(text)?.map(|found| found.span().0 + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, text: &str) -> bool {
        Regex::new(pattern)
            .expect("compiles")
            .find(text)
            .expect("runs")
            .is_some()
    }

    #[test]
    fn a_literal_is_a_literal() {
        assert!(matches("abc", "xxabcxx"));
        assert!(!matches("abc", "xxabxx"));
    }

    #[test]
    fn the_dot_is_any_character() {
        assert!(matches("a.c", "abc"));
        assert!(matches("a.c", "a c"));
    }

    #[test]
    fn the_stars_repeat() {
        assert!(matches("ab*c", "ac"));
        assert!(matches("ab*c", "abbbc"));
        assert!(!matches("ab+c", "ac"));
    }

    #[test]
    fn the_question_mark_makes_it_optional() {
        assert!(matches("ab?c", "ac"));
        assert!(matches("ab?c", "abc"));
    }

    #[test]
    fn a_class_holds_the_letters_it_names() {
        assert!(matches("[abc]+", "bbb"));
        assert!(!matches("[abc]+", "xyz"));
        assert!(matches("[^abc]+", "xyz"));
    }

    #[test]
    fn a_range_holds_the_letters_between() {
        assert!(matches("[a-z]+", "hello"));
        assert!(!matches("[a-z]+", "HELLO"));
    }

    #[test]
    fn the_named_classes_hold_what_they_say() {
        assert!(matches("\\d+", "abc123"));
        assert!(!matches("\\d+", "abc"));
        assert!(matches("\\w+", "a_1"));
        assert!(matches("\\s+", "a b"));
    }

    #[test]
    fn a_group_is_captured() {
        let regex = Regex::new("(\\d+)-(\\d+)").expect("compiles");
        let found = regex.find("12-34").expect("runs").expect("a match");
        let chars: Vec<char> = "12-34".chars().collect();
        assert_eq!(found.group(1, &chars).as_deref(), Some("12"));
        assert_eq!(found.group(2, &chars).as_deref(), Some("34"));
    }

    #[test]
    fn the_alternation_takes_the_first_branch_that_holds() {
        assert!(matches("cat|dog", "a dog here"));
        assert!(matches("cat|dog", "a cat here"));
    }

    #[test]
    fn the_anchors_ask_for_the_ends() {
        assert!(matches("^abc", "abcdef"));
        assert!(!matches("^abc", "xabcdef"));
        assert!(matches("abc$", "xxabc"));
    }

    #[test]
    fn the_count_says_how_many_times() {
        assert!(matches("a{3}", "aaa"));
        assert!(!matches("a{3}", "aa"));
        assert!(matches("a{2,}", "aaaa"));
        assert!(matches("a{2,3}", "aaa"));
        assert!(!matches("a{2,3}", "a"));
    }

    #[test]
    fn the_position_counts_from_one() {
        assert_eq!(find("abc123", "\\d").expect("runs"), Some(4));
        assert_eq!(find("abc", "\\d").expect("runs"), None);
    }

    #[test]
    fn ucp_unicode_properties_and_non_ascii_caseless_work() {
        // The categories, the scripts and the `(*UCP)` are the tables of the
        // Unicode 6.0.0 of the module `unicode`, and they are read, not
        // refused. Measured on the binary of v1.1.37.02: the `\p{L}` holds
        // the `a`, the `\p{Nd}` does not hold the U+00B2, and the
        // `(*UCP)\w` holds the U+00E9.
        assert!(matches("\\p{L}", "a"));
        assert!(!matches("\\p{L}", "7"));
        assert!(!matches("\\p{Nd}", "\u{B2}"));
        // (*UCP) makes \w, \d, \s, \b Unicode-aware while leaving default ASCII untouched.
        assert!(!matches("\\w", "é"));
        assert!(matches("(*UCP)\\w", "é"));
        assert!(matches("(*UCP)\\b[\\w]+\\b", "café"));
        // Unicode General Category properties \p{...} and \P{...} (and single-letter \pL).
        assert!(matches("\\p{L}+", "café"));
        assert!(matches("\\pL+", "Ωμέγα"));
        assert!(matches("\\p{Lu}", "É"));
        assert!(!matches("\\p{Lu}", "é"));
        assert!(matches("\\p{Ll}", "é"));
        assert!(matches("\\p{Nd}", "7"));
        assert!(matches("\\P{L}", "9"));
        assert!(!matches("\\P{L}", "é"));
        assert!(matches("\\p{^L}", "9"));
        assert!(matches("[\\p{L}\\p{Nd}]+", "café42"));
        // Non-ASCII caseless matching under i).
        assert!(matches("i)café", "CAFÉ"));
        assert!(matches("i)[é]", "É"));
        assert!(matches("i)ω", "Ω"));
    }

    #[test]
    fn the_compile_errors_are_the_ones_of_pcre() {
        assert_eq!(
            Regex::new("(a").expect_err("fails"),
            "Compile error 14 at offset 2: missing )"
        );
        assert_eq!(
            Regex::new("[z-a]").expect_err("fails"),
            "Compile error 8 at offset 3: range out of order in character class"
        );
        assert_eq!(
            Regex::new("(?<a>b)(?<a>c)").expect_err("fails"),
            "Compile error 43 at offset 11: two named subpatterns have the same name"
        );
        // The offsets count the units of the UTF-16 text.
        assert_eq!(
            Regex::new("\u{e9})").expect_err("fails"),
            "Compile error 22 at offset 1: unmatched parentheses"
        );
    }

    #[test]
    fn duplicate_named_groups_require_j_option() {
        assert!(Regex::new("(?<x>a)|(?<x>b)").is_err());
        let r1 = Regex::new("J)(?<x>a)|(?<x>b)").expect("J) allows dupnames");
        let m1 = r1.find_at("b", 0).expect("no runtime error").expect("matches b");
        assert_eq!(m1.group(2, &['b']), Some("b".to_string()));
        let r2 = Regex::new("(?J)(?<x>a)|(?<x>b)").expect("(?J) allows dupnames");
        assert!(r2.find_at("a", 0).expect("no runtime error").is_some());
        assert!(Regex::new("(?J)(?<x>a)|(?-J)(?<x>b)").is_err());
        let r3 = Regex::new("(?J:(?<x>a)|(?<x>b))").expect("scoped (?J:...) allows dupnames");
        assert!(r3.find_at("b", 0).expect("no runtime error").is_some());
        assert!(Regex::new("(?J:(?<x>a))(?<x>b)").is_err());
    }

    #[test]
    fn the_patterns_that_pcre_takes_are_taken() {
        for pattern in [
            "\\q",
            "(?P<1a>x)",
            "a{1",
            "()",
            "a{2,",
            "(?i)a",
            "[[:alpha:]]",
            "\\Q(a\\E",
            "\\x{41}",
            "(?P<>x)",
            "a{,2}",
        ] {
            assert!(
                Regex::new(pattern).is_ok(),
                "{pattern}: the official binary takes it"
            );
        }
    }

    #[test]
    fn a_posix_class_holds_what_it_names() {
        assert!(matches("[[:alpha:]]", "a"));
        assert!(!matches("[[:alpha:]]", "1"));
        assert!(matches("[[:^alpha:]]", "1"));
        assert!(matches("[[:digit:][:upper:]]", "7"));
    }

    #[test]
    fn a_hexadecimal_escape_that_holds_no_digits_matches_nothing() {
        assert!(!matches("\\x", "x"));
        assert!(!matches("\\x{zz}", "x{zz}"));
        assert!(matches("\\x41", "A"));
        assert!(matches("\\x{41}", "A"));
    }

    #[test]
    fn the_literals_of_a_quoted_run_are_literals() {
        assert!(matches("\\Q(a\\E", "(a"));
        assert!(matches("\\Q(a", "(a"));
        assert!(matches("[\\Q]a\\E]", "]"));
    }

    #[test]
    fn lookahead_lookbehind_and_inline_flag_groups_work() {
        // Pattern from Gdip_TextToGraphics in Gdip_All.ahk
        let colour = Regex::new("iO)C(?!(entre|enter))([a-f\\d]+)").expect("compiles");
        assert!(colour.find("Centre").expect("runs").is_none());
        let found = colour
            .find("Centre cFF112233")
            .expect("runs")
            .expect("matches hex color");
        let chars: Vec<char> = "Centre cFF112233".chars().collect();
        // Group 1 is `(entre|enter)` inside the negative lookahead; group 2 is `([a-f\d]+)`.
        assert_eq!(found.group(2, &chars).as_deref(), Some("FF112233"));

        // Pattern from Gdip_All.ahk
        assert!(matches("^(?i:BMP|PNG|JPG)$", "png"));
        assert!(!matches("^(?i:BMP|PNG|JPG)$", "gif"));

        // Lookbehind + lookahead
        assert!(matches("(?<=a)b(?=c)", "abc"));
        assert!(!matches("(?<=a)b(?=c)", "xbc"));
        assert!(!matches("(?<=a)b(?=c)", "abx"));
    }

    #[test]
    fn ahk_options_prefix_case_insensitive_multiline_dotall_and_ungreedy() {
        assert!(matches("i)(disable|check)", "Check"));
        assert!(matches("i)(disable|check)", "DISABLE"));
        assert!(matches("im)^foo$", "bar\nFOO\nbaz"));
        assert!(matches("is)a.*b", "a\nb"));
        assert!(!matches("a.*b", "a\nb"));
        let ungreedy = Regex::new("U)a.+b").expect("compiles");
        let found = ungreedy.find("axbyb").expect("runs").expect("a match");
        let chars: Vec<char> = "axbyb".chars().collect();
        assert_eq!(found.text(&chars), "axb");
    }

    #[test]
    fn non_capturing_group_does_not_shift_group_numbers() {
        let regex = Regex::new("(?:foo)(\\d+)").expect("compiles");
        let found = regex.find("foo42").expect("runs").expect("a match");
        let chars: Vec<char> = "foo42".chars().collect();
        assert_eq!(found.group(1, &chars).as_deref(), Some("42"));
    }

    #[test]
    fn extended_mode_dollar_endonly_g_subroutine_and_lookaround_backref_work() {
        assert!(matches("x) a b # ignore comment\n c ", "abc"));
        assert!(matches("D)a$", "a"));
        assert!(!matches("D)a$", "a\n"));
        assert!(matches("^(a+)b\\g<1>$", "aaabaaa"));
        assert!(matches("(?=(?P<a>x))\\k<a>", "x"));
    }

    #[test]
    fn reset_start_k_and_lookbehind() {
        let chars: Vec<char> = "abc123def".chars().collect();
        let rx = Regex::new(r"abc\K(?<=abc)(\d+)(*MARK:hit)").expect("compiles");
        let found = rx.find_at_chars(&chars, 0).expect("runs").expect("matches");
        assert_eq!(found.span(), (3, 6));
        assert_eq!(found.text(&chars), "123");
        assert_eq!(found.group(1, &chars).as_deref(), Some("123"));
        assert_eq!(found.mark(), Some("hit"));

        let chars2: Vec<char> = "abc".chars().collect();
        let rx2 = Regex::new(r"(?=a\Kb)abc").expect("compiles");
        let found2 = rx2.find_at_chars(&chars2, 0).expect("runs").expect("matches");
        assert_eq!(found2.span(), (1, 3));
        assert_eq!(found2.text(&chars2), "bc");
    }

    #[test]
    fn regex_rejects_excessive_group_nesting_and_compiles_large_alternation() {
        let deep = format!("{}a{}", "(".repeat(500), ")".repeat(500));
        let err = Regex::new(&deep).expect_err("500 nested groups must fail safely");
        assert!(err.contains("more than"), "unexpected error: {:?}", err);

        let large_alt = (0..1000)
            .map(|i| alloc::format!("(w{i})"))
            .collect::<Vec<_>>()
            .join("|");
        let rx = Regex::new(&large_alt).expect("1000-branch alternation compiles");
        assert!(rx.find("w742").expect("runs").is_some());
        assert!(rx.find("nope").expect("runs").is_none());
    }
}
