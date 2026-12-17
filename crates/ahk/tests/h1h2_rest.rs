//! The criterion `ahk_parent` of the AHK_H, measured on the binaries of the
//! two forks.
//!
//! The source of the v1-H reads the criterion in `WindowSearch::SetCriteria`
//! (`window.cpp:1662-1673`): the name is `parent` after the `ahk_` and it is
//! read without a case, and the value is the `ATOU64` of the text that comes
//! right after it (`util.h:422-468`), so a space is allowed and not required.
//! The criteria are invalid when the handle is not a window, and no window
//! answers them. `IsMatch` compares the handle with `GetParent` of every
//! candidate (`window.cpp:1815-1816` and `1906-1907`).
//!
//! Measured on the binary of the v2-H with a window whose parent is
//! `22417730`: `ahk_parent 22417730`, `AHK_PARENT 22417730`,
//! `ahk_parent22417730`, `ahk_parent  22417730` and `ahk_parent 0x1561142`
//! all name that window; `ahk_parentXYZ 22417730` names none; `ahk_parent
//! 22417731` names none; and `zzz ahk_parent 22417730` names none, because
//! the title is asked too.

use ahk::desktop::TitleMatch;
use ahk::desktop::criteria::{WindowCriteria, the_parent_number_of};

/// The parent of the candidate that the desktop says, in the shape the
/// criterion asks for: the handle of the window that owns it.
const THE_PARENT: i64 = 22_417_730;

/// A candidate window of the session: the title, the class, the executable,
/// the identifier and the process of the window that the criterion is asked
/// about.
const THE_WINDOW: (&str, &str, &str, i64, i64) = ("the title", "TheClass", "the.exe", 7, 9001);

/// Whether the candidate answers the text, with the parent that the machine
/// says it has.
fn answers(text: &str, parent: Option<i64>) -> bool {
    let criteria = WindowCriteria::parse(text);
    criteria
        .matches_with_the_parent(
            THE_WINDOW.0,
            THE_WINDOW.1,
            THE_WINDOW.2,
            THE_WINDOW.3,
            THE_WINDOW.4,
            false,
            TitleMatch::Exact,
            parent,
        )
        .unwrap()
}

/// The text that names the parent of a window is a criterion, and not a
/// title: the title of the criteria is the text before the first criterion.
#[test]
fn the_text_that_names_the_parent_is_not_a_title() {
    let criteria = WindowCriteria::parse("ahk_parent 22417730");
    assert_eq!(criteria.title, "");
}

/// A target that names the parent is a question for the listing of the
/// desktop, which knows the parent of every window, and not one for the
/// fast path of the title.
#[test]
fn the_criterion_of_the_parent_is_a_criterion_beside_the_title() {
    let criteria = WindowCriteria::parse("ahk_parent 22417730");
    assert!(criteria.a_criterion_beside_the_title_is_written());
}

/// The name of the criterion is read without a case, the way the fork reads
/// it (`_tcsnicmp` of the six characters of `parent`).
#[test]
fn the_name_of_the_parent_is_read_without_the_case() {
    for text in ["ahk_parent 22417730", "AHK_PARENT 22417730", "Ahk_Parent 22417730"] {
        let criteria = WindowCriteria::parse(text);
        assert_eq!(criteria.parent.as_deref(), Some("22417730"), "{text}");
        assert_eq!(criteria.title, "", "{text}");
    }
}

/// The space between the name and the value is allowed and not required:
/// `ahk_parent22417730` names the same window that `ahk_parent 22417730`
/// names, and two spaces name it too.
#[test]
fn the_space_after_the_name_of_the_parent_is_not_required() {
    for text in ["ahk_parent22417730", "ahk_parent  22417730"] {
        let criteria = WindowCriteria::parse(text);
        assert_eq!(criteria.parent.as_deref(), Some("22417730"), "{text}");
        assert!(answers(text, Some(THE_PARENT)), "{text}");
    }
}

/// The value is the `ATOU64` of the text that follows the name: the
/// whitespace in front of it is left out, a `0x` in front of a hexadecimal
/// digit makes it hexadecimal, the reading stops at the first character that
/// is not a digit, and a text that holds no digit is the nought handle.
#[test]
fn the_value_of_the_parent_is_read_the_way_the_fork_reads_it() {
    assert_eq!(the_parent_number_of("22417730"), Some(22_417_730));
    assert_eq!(the_parent_number_of("  22417730"), Some(22_417_730));
    assert_eq!(the_parent_number_of("0x1561142"), Some(22_417_730));
    assert_eq!(the_parent_number_of("0X1561142"), Some(22_417_730));
    assert_eq!(the_parent_number_of("22417730abc"), Some(22_417_730));
    assert_eq!(the_parent_number_of("XYZ 22417730"), Some(0));
    assert_eq!(the_parent_number_of(""), Some(0));
    assert_eq!(the_parent_number_of("-1"), Some(-1));
}

/// The window answers the criterion when the parent that the machine says it
/// has is the handle that the text names.
#[test]
fn a_window_answers_when_its_parent_is_the_one_that_is_wanted() {
    assert!(answers("ahk_parent 22417730", Some(THE_PARENT)));
    assert!(answers("AHK_PARENT 22417730", Some(THE_PARENT)));
    assert!(answers("ahk_parent 0x1561142", Some(THE_PARENT)));
    // Another parent does not answer, and neither does the nought handle of
    // a window that has no parent.
    assert!(!answers("ahk_parent 22417731", Some(THE_PARENT)));
    assert!(!answers("ahk_parent 22417730", Some(0)));
}

/// The nought handle is not a window: the criteria of the fork are invalid
/// and no window answers them -- not even a window whose parent is the
/// nought handle.
#[test]
fn the_nought_handle_names_no_window() {
    for text in ["ahk_parent 0", "ahk_parentXYZ 22417730", "ahk_parent"] {
        assert!(!answers(text, Some(0)), "{text}");
        assert!(!answers(text, Some(THE_PARENT)), "{text}");
    }
}

/// A machine that does not say the parent of the candidate names no window:
/// the answer of the fork is no window and not an error.
#[test]
fn a_window_whose_parent_the_machine_does_not_say_answers_nothing() {
    assert!(!answers("ahk_parent 22417730", None));
}

/// The title is asked beside the parent: the measured `zzz ahk_parent
/// 22417730` names no window, and the title of the candidate does.
#[test]
fn the_title_is_asked_beside_the_parent() {
    assert!(!answers("zzz ahk_parent 22417730", Some(THE_PARENT)));
    assert!(answers("the title ahk_parent 22417730", Some(THE_PARENT)));
}

/// The criterion of the parent is asked with the other criteria, and the
/// value of it ends where the next criterion begins.
#[test]
fn the_criterion_of_the_parent_is_asked_with_the_other_criteria() {
    let criteria = WindowCriteria::parse("ahk_parent 22417730 ahk_id 7");
    assert_eq!(criteria.parent.as_deref(), Some("22417730"));
    assert_eq!(criteria.id.as_deref(), Some("7"));
    assert!(answers("ahk_parent 22417730 ahk_id 7", Some(THE_PARENT)));
    assert!(!answers("ahk_parent 22417730 ahk_id 8", Some(THE_PARENT)));
    assert!(!answers("ahk_parent 22417730 ahk_class Other", Some(THE_PARENT)));
}

/// A caller that does not have the parent of the candidate names no window:
/// the criterion is not one that is silently ignored.
#[test]
fn a_caller_that_does_not_have_the_parent_names_no_window() {
    let criteria = WindowCriteria::parse("ahk_parent 22417730");
    assert!(!criteria
        .matches(
            THE_WINDOW.0,
            THE_WINDOW.1,
            THE_WINDOW.2,
            THE_WINDOW.3,
            THE_WINDOW.4,
            false,
            TitleMatch::Exact,
        )
        .unwrap());
}

/// The other criteria are the ones they were: the criterion of the parent is
/// an addition, and a text that does not name it is read as it was.
#[test]
fn the_other_criteria_are_the_ones_they_were() {
    let criteria = WindowCriteria::parse("the title ahk_class TheClass");
    assert_eq!(criteria.parent, None);
    assert_eq!(criteria.class.as_deref(), Some("TheClass"));
    assert_eq!(criteria.title, "the title");
    assert!(criteria
        .matches(
            THE_WINDOW.0,
            THE_WINDOW.1,
            THE_WINDOW.2,
            THE_WINDOW.3,
            THE_WINDOW.4,
            false,
            TitleMatch::Exact,
        )
        .unwrap());
}
