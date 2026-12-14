//! The caseless of a pattern outside the ASCII.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02 (`C:\Program Files\AutoHotkey\v1.1.37.02\AutoHotkeyU64.exe`,
//! run through `scripts/h5-threads-probes/launcher.py` on a desktop of its
//! own) by the probes `scripts/v1-regex-rest3-probes/official-rest3.ahk` and
//! `official-rest3j.ahk`, and on the binary of the v2.0.33 by
//! `official-rest3j-v2.ahk`: the two answer the same on every case, so the
//! fold is the one of the engine and not the one of a dialect.
//!
//! The fold of PCRE is not the one of the Unicode case folding: the pattern
//! is the side that folds, and a character folds to the one mapping of the
//! `UnicodeData.txt` of the Unicode 6.0.0. Measured: the `i)` that holds the
//! U+212A folds it to the `k` and finds the `k`, while the `i)k` does not
//! find the U+212A, and the `i)` of the U+1C5 (the title case of the digraph)
//! finds the U+1C4 (its uppercase) and not the U+1C6 (its lowercase).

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

/// The pattern folds to the text: the `i)` of the one finds the other.
#[test]
fn the_pattern_folds_to_the_text() {
    // Measured: the `i)` of the U+00E9 holds the U+00C9, the `i)` of the
    // U+1E9E holds the U+00DF, and the `i)` of the U+1C5 holds the U+1C4.
    assert_the_place("i)\u{E9}", "\u{C9}", 1);
    assert_the_place("i)\u{1E9E}", "\u{DF}", 1);
    assert_the_place("i)\u{1C5}", "\u{1C4}", 1);
    assert_the_place("i)\u{212A}", "k", 1);
    // The character that is already the one of the pattern holds.
    assert_the_place("i)\u{C9}", "\u{C9}", 1);
}

/// The text does not fold to the pattern: PCRE folds the pattern, and the
/// U+212A, the U+1E9E and the U+1C6 are not what the ASCII or the small
/// letter of the pattern folds to.
#[test]
fn the_text_does_not_fold_to_the_pattern() {
    // Measured: the `i)k` does not hold the U+212A, the `i)K` does not hold
    // it either, and the `i)` of the U+00DF does not hold the U+1E9E,
    // because the `UnicodeData.txt` of the Unicode 6.0.0 has no uppercase
    // mapping of the U+00DF.
    assert_the_place("i)k", "\u{212A}", 0);
    assert_the_place("i)K", "\u{212A}", 0);
    assert_the_place("i)\u{DF}", "\u{1E9E}", 0);
    assert_the_place("i)\u{1C4}", "\u{1C5}", 0);
    // The two sigmas have the same uppercase and neither folds to the other.
    assert_the_place("i)\u{3C3}", "\u{3C2}", 0);
}

/// A class folds its members the way a character of the pattern folds, and
/// not the other way round.
#[test]
fn a_class_folds_its_members() {
    // Measured: the `i)[` U+00E9 `]` holds the U+00C9, and the `i)[k]` does
    // not hold the U+212A.
    assert_the_place("i)[\u{E9}]", "\u{C9}", 1);
    assert_the_place("i)[k]", "\u{212A}", 0);
    assert_the_place("i)[a-z]", "\u{212A}", 0);
    assert_the_place("i)[a-z]", "K", 1);
    assert_the_place("i)[\u{1E9E}]", "\u{DF}", 1);
}

/// The backreference of the v1 is caseless over the ASCII, which is what was
/// measured; the fold outside the ASCII is not measured for it.
#[test]
fn the_backreference_is_caseless_over_the_ascii() {
    assert_the_place("i)(a)\\1", "aA", 1);
    assert_the_place("i)(a)\\1", "ab", 0);
}
