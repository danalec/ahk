//! The tables of the general categories, of the scripts and of the other
//! case of the Unicode 6.0.0, which is the version that the PCRE of the
//! v1.1.37.02 was built with, and the lookups that the pattern asks of
//! them.
//!
//! The tables are **generated**: they are written by
//! `scripts/v1-regex-rest3-probes/make-unicode-tables.py`, from the
//! `UnicodeData.txt`, the `Scripts.txt` and the
//! `PropertyValueAliases.txt` of the Unicode 6.0.0, into `tables.rs` beside
//! this file. The lookups of this file are written by hand. Do not edit a
//! table by hand: change the script, and measure the answer of the official
//! binary. Measured, the tables of the binary are the ones of the 6.0.0 and
//! not the ones of a later version: the `\p{Sc}` of the U+20B9 holds and the
//! one of the U+20BA (assigned by the 6.2.0) does not, the `\p{Lo}` of the
//! U+2B740 (the CJK extension D of the 6.0.0) holds, the `\p{Lo}` of the
//! U+110D0 (the Sora Sompeng of the 6.1.0) does not and the `\p{Cn}` of it
//! does, the `\p{Sora}` is an unknown name, and the `\p{Z}` of the U+180E
//! holds -- the character was a `Zs` up to the 6.2.0.

mod tables;

pub use tables::*;

/// One range of a table: the first and the last code point, both
/// included.
pub type Range = (u32, u32);

/// The ranges of the `\w` of the `(*UCP)`.
const THE_WORD: &[Range] = &THE_UNICODE_WORD;
/// The ranges of the `\d` of the `(*UCP)`.
const THE_DIGIT: &[Range] = &THE_UNICODE_DIGIT;
/// The ranges of the `\s` of the `(*UCP)`.
const THE_SPACE: &[Range] = &THE_UNICODE_SPACE;

/// The names that PCRE reads and that are not a category or a script: the
/// `L&` of the letters of a case, the `Xan` of the letters and the digits,
/// the `Xps` and the `Xsp` of the white space and the `Xwd` of the word
/// characters.
const THE_NAMES: [(&str, &[Range]); 5] = [
    ("L&", &THE_L_AND),
    ("Xan", &THE_XAN),
    ("Xps", &THE_XPS),
    ("Xsp", &THE_XPS),
    ("Xwd", &THE_XWD),
];

/// Whether one table of the ranges holds a character.
fn a_table_holds(table: &[Range], character: char) -> bool {
    let code = character as u32;
    table
        .binary_search_by(|(first, last)| {
            if *last < code {
                core::cmp::Ordering::Less
            } else if *first > code {
                core::cmp::Ordering::Greater
            } else {
                core::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// The ranges of a name of a property of the pattern, when the name is one
/// that PCRE knows.
///
/// The name of a script is the one of the `Scripts.txt` (`Greek`), the short
/// one of the `PropertyValueAliases.txt` (`Grek`) or the long one. The case
/// of the letters is a part of the name, the way PCRE reads it: measured on
/// the binary of v1.1.37.02, the `\p{greek}` is `Compile error 47`, and so
/// is the `\p{GREEK}`.
pub fn the_ranges_of(name: &str) -> Option<&'static [Range]> {
    // The white space of the `\s` of the `(*UCP)`, which is the table of the
    // `Zs` and of the four whitespace characters of the ASCII that the `\s`
    // of the v1 holds. It is not the `Xps` of PCRE: measured on the binary
    // of v1.1.37.02, the `(*UCP)\s` does not hold the vertical tab and the
    // `\p{Xps}` does.
    if name == "Space" {
        return Some(THE_SPACE);
    }
    if let Some((_, ranges)) = THE_CATEGORIES.iter().find(|(known, _)| *known == name) {
        return Some(ranges);
    }
    if let Some((_, ranges)) = THE_SCRIPTS.iter().find(|(known, _)| *known == name) {
        return Some(ranges);
    }
    if let Some((_, ranges)) = THE_NAMES.iter().find(|(known, _)| *known == name) {
        return Some(ranges);
    }
    let (_, script) = THE_SCRIPT_ALIASES
        .iter()
        .find(|(known, _)| *known == name)?;
    let (_, ranges) = THE_SCRIPTS.iter().find(|(known, _)| known == script)?;
    Some(ranges)
}

/// Whether the name is one of the properties of PCRE, which is whether a
/// table of the module answers it.
pub fn is_a_name(name: &str) -> bool {
    the_ranges_of(name).is_some()
}

/// Whether a character is one of the letters, the marks, the digits or the
/// connector punctuation of the Unicode, or the U+200C and the U+200D:
/// the `\w` of the `(*UCP)`.
pub fn is_a_word(character: char) -> bool {
    a_table_holds(THE_WORD, character)
}

/// Whether a character is a digit of the Unicode: the `\d` of the
/// `(*UCP)`.
pub fn is_a_digit(character: char) -> bool {
    a_table_holds(THE_DIGIT, character)
}

/// Whether a character is a white space of the Unicode: the `\s` of the
/// `(*UCP)`.
pub fn is_a_space(character: char) -> bool {
    a_table_holds(THE_SPACE, character)
}

/// The character that is the other case of a character, when it has one.
///
/// The fold is the one of a caseless pattern of PCRE, and it is the simple
/// mapping of the `UnicodeData.txt` of the 6.0.0: measured on the binary of
/// the v1.1.37.02, the `i)` of the U+212A folds to the `k` and finds it,
/// the `i)` of the U+1C5 folds to the U+1C4 (its uppercase) and finds it,
/// and the `i)` of the U+00DF does not fold to the U+1E9E, because the
/// character has no uppercase mapping in that version.
pub fn the_other_case(character: char) -> Option<char> {
    let code = character as u32;
    let at = THE_OTHER_CASE
        .binary_search_by(|(one, _)| one.cmp(&code))
        .ok()?;
    char::from_u32(THE_OTHER_CASE[at].1)
}

