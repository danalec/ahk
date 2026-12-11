//! The Unicode properties of a pattern, and the `(*UCP)`.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02 (`C:\Program Files\AutoHotkey\v1.1.37.02\AutoHotkeyU64.exe`,
//! run through `scripts/h5-threads-probes/launcher.py` on a desktop of its
//! own) by the probe `scripts/v1-regex-rest3-probes/official-rest3.ahk`.
//! The answers are in `official-rest3.txt` beside it.
//!
//! The engine is asked directly: the properties are a part of the pattern
//! and nothing of them needs the runtime. The `\p{L}` that the official
//! binary answers the place 1 for is the `Char('a')` of the same text.

use ahk::regex::Regex;

/// Where the pattern finds a match in the text, counting from one, or the
/// zero when it finds none.
fn the_place_of(pattern: &str, text: &str) -> usize {
    let regex = Regex::new(pattern).unwrap_or_else(|reason| panic!("{pattern}: {reason}"));
    match regex.find(text) {
        Ok(Some(found)) => found.span().0 + 1,
        Ok(None) => 0,
        Err(reason) => panic!("{pattern} on {text:?}: {reason}"),
    }
}

/// The place of a match that was measured on the official binary.
fn assert_the_place(pattern: &str, text: &str, place: usize) {
    assert_eq!(
        the_place_of(pattern, text),
        place,
        "{pattern} on {text:?} (U+{:04X})",
        text.chars().next().unwrap_or('\0') as u32
    );
}

/// A pattern that the official binary refuses with a compile error.
fn assert_refused_with(pattern: &str, message: &str) {
    match Regex::new(pattern) {
        Ok(_) => panic!("{pattern}: the official binary refuses it with {message}"),
        Err(reason) => assert_eq!(reason, message, "{pattern}"),
    }
}

/// The categories of one letter hold what the tables of the Unicode 6.0.0
/// hold, not what the predicates of the core hold.
///
/// Measured on the binary of v1.1.37.02: the `\p{L}` holds the `a` at the
/// place 1 and does not hold the U+0345, the U+05B0, the U+0E31 or the
/// U+2160, which `char::is_alphabetic` holds; the `\p{Lu}` holds the `A`
/// and does not hold the U+2160, which `char::is_uppercase` holds; the
/// `\p{Nd}` holds the `7` and does not hold the U+00B2, which
/// `char::is_numeric` holds.
#[test]
fn the_categories_are_the_tables_of_the_unicode_six() {
    assert_the_place("\\p{L}", "abc", 1);
    assert_the_place("\\p{Lu}", "A", 1);
    assert_the_place("\\p{Nd}", "7", 1);
    assert_the_place("\\p{Nd}", "\u{B2}", 0);
    assert_the_place("\\p{L}", "\u{345}", 0);
    assert_the_place("\\p{L}", "\u{5B0}", 0);
    assert_the_place("\\p{L}", "\u{E31}", 0);
    assert_the_place("\\p{L}", "\u{2160}", 0);
    assert_the_place("\\p{Lu}", "\u{2160}", 0);
}

/// The tables are the ones of the Unicode 6.0.0, which is the version that
/// the binary was built with, and not the ones of the 8.0.0 of the core.
///
/// Measured on the binary of v1.1.37.02: the `\p{Sc}` holds the U+20B9
/// (assigned by the 6.0.0) and not the U+20BA (assigned by the 6.2.0); the
/// `\p{Lo}` holds the U+2B740 (the CJK extension D of the 6.0.0) and not the
/// U+110D0 (the Sora Sompeng of the 6.1.0), which the `\p{Cn}` holds; the
/// `\p{Cf}` does not hold the U+061C (the 6.3.0) and the `\p{Lu}` does not
/// hold the U+037F (the 7.0.0); and the `\p{Sora}` and the `\p{Mero}` are
/// names that the binary does not know.
#[test]
fn the_tables_are_the_ones_of_the_unicode_six() {
    assert_the_place("\\p{Sc}", "\u{20B9}", 1);
    assert_the_place("\\p{Sc}", "\u{20BA}", 0);
    assert_the_place("\\p{Lo}", "\u{2B740}", 1);
    assert_the_place("\\p{Lo}", "\u{110D0}", 0);
    assert_the_place("\\p{Cn}", "\u{110D0}", 1);
    assert_the_place("\\p{Cf}", "\u{61C}", 0);
    assert_the_place("\\p{Lu}", "\u{37F}", 0);
    assert_refused_with(
        "\\p{Sora}",
        "Compile error 47 at offset 7: unknown property name after \\P or \\p",
    );
    assert_refused_with(
        "\\p{Mero}",
        "Compile error 47 at offset 7: unknown property name after \\P or \\p",
    );
}

/// The `\p{Z}` is the separator of the Unicode 6.0.0: it holds the space
/// and the U+180E, and it does not hold the tab.
///
/// Measured on the binary of v1.1.37.02: `\p{Z}` on the space answers the
/// place 1, on U+180E the place 1 and on the tab the zero. The Unicode of
/// the core reads the U+180E as a format character, so a table of the core
/// answers the zero for it.
#[test]
fn the_separator_holds_the_one_that_the_core_does_not() {
    assert_the_place("\\p{Z}", " ", 1);
    assert_the_place("\\p{Z}", "\u{180E}", 1);
    assert_the_place("\\p{Z}", "\t", 0);
}

/// The scripts are the ones of the `Scripts.txt`, and the name that PCRE
/// reads for one is the one of the file.
#[test]
fn the_scripts_are_read_by_the_name_of_pcre() {
    assert_the_place("\\p{Greek}", "\u{3B1}", 1);
    assert_the_place("\\p{Greek}", "a", 0);
    assert_the_place("\\p{Latin}", "a", 1);
    // The short name of the alias file names the same table.
    assert_the_place("\\p{Grek}", "\u{3B1}", 1);
}

/// The `\p{Xan}` and the `\p{L&}` are the ones of PCRE: the letters and the
/// digits of the Unicode, and the letters of any case.
#[test]
fn the_properties_of_pcre_that_are_not_categories_are_there() {
    assert_the_place("\\p{Xan}", "a", 1);
    assert_the_place("\\p{Xan}", "7", 1);
    assert_the_place("\\p{L&}", "a", 1);
    assert_the_place("\\p{L&}", "A", 1);
    assert_the_place("\\p{L&}", "7", 0);
}

/// The negation of a property, the one-letter spelling and the class that
/// holds a property.
#[test]
fn the_negation_and_the_short_spellings() {
    assert_the_place("\\P{L}", "a", 0);
    assert_the_place("\\P{L}", "7", 1);
    assert_the_place("\\pL", "a", 1);
    assert_the_place("\\PL", "a", 0);
    assert_the_place("[\\p{L}]", "a", 1);
    assert_the_place("[\\p{L}]", "7", 0);
    assert_the_place("^\\p{L}+$", "abc", 1);
    assert_the_place("\\p{L}+", "12abc", 3);
}

/// The `^` in front of the name inside the braces negates the property.
///
/// Measured on the binary of v1.1.37.02: the `\p{^L}` holds the `7` and not
/// the `a`, and the `\p{^Any}` holds nothing.
#[test]
fn the_caret_inside_the_braces_negates() {
    assert_the_place("\\p{^L}", "a", 0);
    assert_the_place("\\p{^L}", "7", 1);
    assert_the_place("\\p{^Any}", "a", 0);
}

/// A name that PCRE does not know is refused at the offset of the closing
/// brace.
#[test]
fn a_property_that_does_not_exist_is_refused() {
    assert_refused_with(
        "\\p{Nope}",
        "Compile error 47 at offset 7: unknown property name after \\P or \\p",
    );
    assert_refused_with(
        "[\\p{Nope}]",
        "Compile error 47 at offset 8: unknown property name after \\P or \\p",
    );
}

/// The `(*UCP)` makes the classes of the pattern the ones of the Unicode.
///
/// Measured on the binary of v1.1.37.02: the `(*UCP)\d` holds the U+0663
/// and the `\d` does not, the `(*UCP)\w` holds the U+00E9 and the `\w` does
/// not, and the `(*UCP)\p{Z}` holds the space.
#[test]
fn the_ucp_turns_the_classes_into_the_ones_of_the_unicode() {
    // Without the verb, the classes are the ones of the ASCII.
    assert_the_place("\\d", "\u{663}", 0);
    assert_the_place("\\w", "\u{E9}", 0);
    // With it, the ones of the Unicode.
    assert_the_place("(*UCP)\\d", "\u{663}", 1);
    assert_the_place("(*UCP)\\w", "\u{E9}", 1);
    assert_the_place("(*UCP)\\p{Z}", " ", 1);
    assert_the_place("(*UCP)a", "a", 1);
    // The negation follows the table that the verb chose.
    assert_the_place("(*UCP)\\D", "\u{663}", 0);
    assert_the_place("(*UCP)\\W", "\u{E9}", 0);
    assert_the_place("(*UCP)[\\d]", "\u{663}", 1);
    assert_the_place("(*UCP)[^\\d]", "a", 1);
    // The boundaries are the word characters of the table.
    assert_the_place("(*UCP)\\b\u{E9}\\b", "\u{E9}", 1);
    assert_the_place("\\b\u{E9}\\b", "\u{E9}", 0);
}

/// The `(*UCP)` that sits after the start of the pattern is refused the way
/// the other verbs of the options are.
#[test]
fn the_ucp_that_is_not_at_the_start_is_refused() {
    assert_refused_with(
        "a(*UCP)b",
        "Compile error 60 at offset 6: (*VERB) not recognized",
    );
}
