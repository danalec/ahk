//! The criteria that name a window.
//!
//! Both dialects accept criteria that are not a title: `ahk_class`,
//! `ahk_exe`, `ahk_id`, `ahk_pid` and `ahk_group`. The text that a script
//! gives is read here, once, and the parts that it has are kept apart.
//!
//! The rules were measured on the binaries of v1.1.37.02 and of
//! v2.0.33, and the two agree on every case that was
//! asked:
//!
//! - the name of the criterion is at the start of the text or after a
//!   space, and the space that separates it from the text before it
//!   belongs to the text before it;
//! - the name of the criterion is read without a case: `AHK_CLASS` is the
//!   same criterion as `ahk_class`;
//! - the value of the criterion is everything that follows the name of
//!   it, with the spaces in front of it left out, and it ends where the
//!   next criterion begins;
//! - the title is the text that is before the first criterion;
//! - `ahk_class` compares the class of the window, and the case
//!   matters in the v2; the v2.1-alpha.18 compares it without a case
//!   when the mode is not the RegEx mode;
//! - `ahk_exe` compares the name of the executable of the window, and
//!   the case does not matter;
//! - `ahk_opt` (v2.1-alpha.25) overrides the title-match settings for
//!   the one search that carries it;
//! - `ahk_id` and `ahk_pid` take a whole number, and the number may be
//!   written in hexadecimal with a `0x` in front of it; a number that
//!   is not a number names no window at all;
//! - a criterion without a value names no window;
//! - `ahk_group` names a window group of the script, and the name of the
//!   group ends at the first space (source `window.cpp` of v1.1.37.02,
//!   `WindowSearch::SetCriteria`: "Group names can't contain spaces, so
//!   terminate at the first one to exclude any `ahk_` criteria that come
//!   afterward"), so `ahk_group g ahk_class X` asks for a member of the
//!   group `g` whose class is `X`; the group is not matched here -- the
//!   runtime has the groups, and it asks the membership (measured on the
//!   binary of v1.1.37.02, `scripts/v1-probes/probe-wingroup.ahk`); a
//!   group that the script did not add names no window;
//! - two criteria of the same kind are both asked, and the last one of
//!   them is the one that counts; the v2.1 makes an exception of `ahk_id`:
//!   two of them name no window at all (alpha.10).

use crate::desktop::TitleMatch;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// The names of the criteria that the machine reads.
const THE_NAMES: [&str; 7] = [
    "ahk_class", "ahk_exe", "ahk_id", "ahk_parent", "ahk_pid", "ahk_opt", "ahk_group",
];

/// The parts of the text that names a window.
///
/// The title is the text that is left after the criteria are read. It
/// is empty when the text was made only of criteria.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowCriteria {
    /// The title of the window that is wanted.
    pub title: String,
    /// The class of the window that is wanted, and the empty text when
    /// the text did not name a class.
    pub class: Option<String>,
    /// The name of the executable of the window that is wanted, and the
    /// empty text when the text did not name one.
    pub exe: Option<String>,
    /// The identifier of the window that is wanted, and the empty text
    /// when the text did not name one.
    ///
    /// The text is kept as it is, and not as a number: a number that is
    /// not a number names no window, and the tree has to know the
    /// difference between a criterion that was not written and a
    /// criterion that cannot be answered.
    pub id: Option<String>,
    /// Whether the text named `ahk_id` more than once.
    ///
    /// The v1 and the v2 let the last of them count. Measured on the notes
    /// of v2.1-alpha.10: two `ahk_id` criteria name no window, even when
    /// the last one names a window that is there.
    pub the_id_is_written_twice: bool,
    /// The process of the window that is wanted, and the empty text
    /// when the text did not name one.
    pub pid: Option<String>,
    /// The parent of the window that is wanted, and the empty text when
    /// the text did not name one.
    ///
    /// The text is kept as it is, and the number of it is read the way the
    /// fork reads it (`ATOU64` of the text that follows the name): a value
    /// that is not a window makes the criteria invalid, and no window
    /// answers them.
    pub parent: Option<String>,
    /// The settings that `ahk_opt` overrides for this one search.
    ///
    /// The text is kept as it was written: the title-match mode is read
    /// out of it when the criteria are matched, and only behind the gate.
    pub options: Option<String>,
    /// The name of the window group that the window has to be a member of,
    /// and the empty text when the text did not name one.
    ///
    /// The name ends at the first space or tab of it: measured on the
    /// binary of v1.1.37.02, `ahk_group Both` finds the members of the
    /// group and `ahk_group Both ahk_class Notepad` finds none. The name is
    /// read without a case: `ahk_group mygroup` and `AHK_GROUP MyGroup`
    /// name the same group. A name that is empty names no window.
    pub group: Option<String>,
    /// Whether the class is compared without a case outside the RegEx
    /// mode. The gate of the v2.1 sets it; the v2 keeps the case.
    pub the_class_ignores_case: bool,
    /// Whether the target is the window that has the focus.
    ///
    /// The title `A` alone is that window: the v1 and the v2 ask for it
    /// that way. The rule is the macro of the v1 (source `window.h:30-31`
    /// of v1.1.37.02): the text has to be the `A` and nothing else, and
    /// nothing else may be asked for -- a text or an exclusion makes the
    /// `A` a plain title.
    ///
    /// Measured on the binary of v1.1.37.02: the `WinExist("A")` answers
    /// the handle of the window that has the focus (`0x170de4`). Measured
    /// on the binary of v2.0.33: the `WinExist("A")` answers the
    /// identifier of that window (`1510884`).
    pub the_active_window: bool,
}

impl WindowCriteria {
    /// Reads the criteria of the text that names a window.
    ///
    /// The text that is given is read from the left, and each criterion
    /// that is found takes the text that follows it. The title is what
    /// is before the first criterion.
    pub fn parse(text: &str) -> WindowCriteria {
        Self::parse_in(text, crate::dialect::v2())
    }

    /// Reads the criteria in the dialect of the script.
    ///
    /// The case of the class and the `ahk_opt` criterion are the two rules
    /// that the gate changes: the v2.1 compares classes without a case
    /// outside the RegEx mode and reads the options of a search.
    pub fn parse_in(text: &str, dialect: &dyn crate::dialect::Dialect) -> WindowCriteria {
        let mut criteria = WindowCriteria {
            the_class_ignores_case: dialect.the_struct_keyword_is_known(),
            ..Default::default()
        };
        let found = the_criteria_of(text);
        // The title is the text that is before the first criterion. The
        // space that separates the criterion from the text belongs to the
        // text and not to the criterion: measured on the binary of
        // v2.0.33, one space more in the text makes the
        // title not match the window.
        let first = match found.first() {
            Some((at, _)) => *at,
            None => {
                criteria.title = text.to_string();
                criteria.the_active_window = the_criteria_name_the_active_window(&criteria);
                return criteria;
            }
        };
        let mut title_end = first;
        if title_end > 0 && text.as_bytes()[title_end - 1] == b' ' {
            title_end -= 1;
        }
        criteria.title = text[..title_end].to_string();
        // Each criterion has the text that comes after it, and the text
        // ends where the criterion that comes next begins.
        for (number, (at, name)) in found.iter().enumerate() {
            let start = at + name.len();
            let mut end = match found.get(number + 1) {
                Some((next, _)) => *next,
                None => text.len(),
            };
            // The space that separates the value from the criterion that
            // comes next is not part of the value. The space that is at
            // the end of the text is part of the value: measured on the
            // binary of v2.0.33, `ahk_class Notepad `
            // does not find the window of the `Notepad`.
            if number + 1 < found.len() {
                while end > start && text.as_bytes()[end - 1].is_ascii_whitespace() {
                    end -= 1;
                }
            }
            let value = text[start..end].trim_start().to_string();
            if *name == "ahk_group" {
                // The name of the group ends at its first space or tab.
                criteria.group = Some(
                    value
                        .split([' ', '\t'])
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                );
                continue;
            }
            match *name {
                "ahk_class" => criteria.class = Some(value),
                "ahk_exe" => criteria.exe = Some(value),
                "ahk_id" => {
                    if criteria.id.is_some() {
                        criteria.the_id_is_written_twice = true;
                    }
                    criteria.id = Some(value);
                }
                "ahk_pid" => criteria.pid = Some(value),
                "ahk_parent" => criteria.parent = Some(value),
                "ahk_opt" => criteria.options = Some(value),
                _ => {}
            }
        }
        criteria
    }

    /// Whether the text named a criterion that is not the title: a class,
    /// an executable, an identifier, a process, a group, or the options of
    /// a search.
    ///
    /// A window of the script is asked only its title by the fast path of
    /// the window commands; a target that names one of these is a question
    /// for the listing of the desktop, which knows the class and the
    /// process of every window.
    pub fn a_criterion_beside_the_title_is_written(&self) -> bool {
        self.class.is_some()
            || self.exe.is_some()
            || self.id.is_some()
            || self.pid.is_some()
            || self.parent.is_some()
            || self.group.is_some()
            || self.options.is_some()
    }

    /// Whether a group is asked for, directly or through the options of the
    /// target that a group adds.
    pub fn the_group_is_named(&self) -> bool {
        self.group.is_some()
    }

    /// The title-match mode of this one search.
    ///
    /// The v2.1-alpha.25 gives `ahk_opt` the values of `SetTitleMatchMode`,
    /// and they override the settings of the script for the title and the
    /// class of this search only. The other values of the criterion -- the
    /// speed and the hidden windows -- are not carried by the language
    /// crate: the speed changes nothing in a text match, and the hidden
    /// windows are the desktop's matter.
    pub fn the_title_match_mode(
        &self,
        default: TitleMatch,
        dialect: &dyn crate::dialect::Dialect,
    ) -> TitleMatch {
        if !dialect.the_struct_keyword_is_known() {
            return default;
        }
        let Some(options) = &self.options else {
            return default;
        };
        let mut mode = default;
        for option in options.split_whitespace() {
            if option.eq_ignore_ascii_case("1") {
                mode = TitleMatch::Starts;
            } else if option.eq_ignore_ascii_case("2") {
                mode = TitleMatch::Contains;
            } else if option.eq_ignore_ascii_case("3") {
                mode = TitleMatch::Exact;
            } else if option.eq_ignore_ascii_case("regex") {
                mode = TitleMatch::Pattern;
            }
            // `Fast`, `Slow`, `Hidden` and `HiddenText` are the other values
            // of the criterion. The speed changes nothing in a text match,
            // and the hidden windows are the desktop's matter.
        }
        mode
    }

    /// Whether the window answers the criteria.
    ///
    /// The class and the executable and the identifier and the process
    /// are asked only when the text named them. The title is asked only
    /// when there is one, and with the mode that the script has set.
    ///
    /// The class is compared without a case when the gate of the v2.1 is
    /// on and the mode is not the RegEx mode (alpha.18).
    ///
    /// The target that is the window that has the focus is answered by the
    /// flag of the window: the title `A` alone is that window, and not a
    /// title that a window begins with.
    ///
    /// A criterion whose value is not a number names no window: measured
    /// on the binary of v2.0.33, `ahk_id abc` does not
    /// answer a window, and it does not answer every window either.
    ///
    /// WHY the allowance: the window is asked one thing at a time, and the
    /// callers do not have the same shape of window: the runtime has the
    /// `WindowInfo` and the desktop of the Windows machine has its own.
    #[allow(clippy::too_many_arguments)]
    pub fn matches(
        &self,
        title: &str,
        class: &str,
        exe: &str,
        id: i64,
        pid: i64,
        active: bool,
        mode: TitleMatch,
    ) -> Result<bool, String> {
        // A caller that does not have the parent of the candidate asks the
        // criteria without it: a text that named `ahk_parent` then names no
        // window, the way the fork answers when the criteria are invalid.
        self.matches_with_the_parent(title, class, exe, id, pid, active, mode, None)
    }

    /// Whether the window answers the criteria, with the parent that the
    /// desktop says the candidate has.
    ///
    /// The criterion `ahk_parent` is the one that needs it: the caller asks
    /// the desktop (`WindowsRead::window_parent`) for the parent of every
    /// candidate and gives it here. `None` is the answer of a machine that
    /// does not say and of a handle that is not a window of it.
    ///
    /// Measured on the binary of the v2-H with a window whose parent is
    /// `22417730`: `ahk_parent 22417730`, `AHK_PARENT 22417730`,
    /// `ahk_parent22417730`, `ahk_parent  22417730` and
    /// `ahk_parent 0x1561142` all name that window; `ahk_parentXYZ 22417730`
    /// names none, because the reading of the value stops at the `X` and
    /// the nought handle is not a window; `ahk_parent 22417731` names none;
    /// and `zzz ahk_parent 22417730` names none, because the title is asked
    /// too.
    #[allow(clippy::too_many_arguments)]
    pub fn matches_with_the_parent(
        &self,
        title: &str,
        class: &str,
        exe: &str,
        id: i64,
        pid: i64,
        active: bool,
        mode: TitleMatch,
        parent: Option<i64>,
    ) -> Result<bool, String> {
        // The title `A` alone is the window that has the focus.
        if self.the_active_window {
            return Ok(active);
        }
        // A window group is asked by the runtime, which has the groups of
        // the script, and not by a desktop: a desktop that is asked a
        // title with the criterion names no window. Measured on the binary
        // of v1.1.37.02: `ahk_group NoSuchGroup` finds nothing -- the title
        // before the criterion is empty, and an empty title would be every
        // window.
        if self.group.is_some() {
            return Ok(false);
        }
        if let Some(wanted) = &self.class {
            let answers = if self.the_class_ignores_case && mode != TitleMatch::Pattern {
                wanted.eq_ignore_ascii_case(class)
            } else {
                wanted == class
            };
            if wanted.is_empty() || !answers {
                return Ok(false);
            }
        }
        if let Some(wanted) = &self.exe
            && (wanted.is_empty() || !wanted.eq_ignore_ascii_case(exe)) {
                return Ok(false);
            }
        if let Some(wanted) = &self.id {
            match the_number_of(wanted) {
                Some(number) if number == id => {}
                _ => return Ok(false),
            }
        }
        if let Some(wanted) = &self.parent {
            // The nought handle is not a window: the criteria of the fork
            // are invalid (`window.cpp:1668-1672` of the v1-H) and no
            // window answers them.
            match (the_parent_number_of(wanted), parent) {
                (Some(number), Some(parent)) if number != 0 && number == parent => {}
                _ => return Ok(false),
            }
        }
        if let Some(wanted) = &self.pid {
            match the_number_of(wanted) {
                Some(number) if number == pid => {}
                _ => return Ok(false),
            }
        }
        if self.title.is_empty() {
            return Ok(true);
        }
        mode.matches(title, &self.title)
    }
}

/// Whether the title is the `A` that names the window that has the focus.
///
/// The `A` alone is that window, in the v1 and in the v2. A title that
/// carries a criterion beside it is a plain title: the `A ahk_class X` is
/// the title `A` and the class `X`, and not the window that has the focus.
pub fn the_title_is_the_active_window(title: &str) -> bool {
    title == "A" || title == "a"
}

/// Whether the criteria name the window that has the focus.
///
/// The `A` alone is that window, in the v1 and in the v2. A title that
/// carries a criterion beside it is a plain title: the `A ahk_class X` is
/// the title `A` and the class `X`, and not the window that has the focus.
fn the_criteria_name_the_active_window(criteria: &WindowCriteria) -> bool {
    the_title_is_the_active_window(&criteria.title)
        && criteria.class.is_none()
        && criteria.exe.is_none()
        && criteria.id.is_none()
        && criteria.pid.is_none()
        && criteria.parent.is_none()
        && criteria.options.is_none()
        && criteria.group.is_none()
}

/// The criteria of the text, and where each one begins.
///
/// The name of the criterion is at the start of the text or after a
/// space: the text `xxahk_class` is a title and not a criterion. The
/// name is read without the case: measured on the binary of v2.0.33 `AHK_CLASS Notepad` finds the same window that
/// `ahk_class Notepad` finds.
///
/// The cut of the text is on the boundary of a character: the title of
/// the window that has the focus may carry a character of more than one
/// byte -- a LRM of the title of this machine is one -- and the cut of
/// the name of the criterion falls inside it. The text is cut with
/// `get`, that gives nothing when the cut is not on the boundary of a
/// character, and the name of the criterion is not there.
fn the_criteria_of(text: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for (at, _) in text.char_indices() {
        if at != 0 && text.as_bytes()[at - 1] != b' ' {
            continue;
        }
        for name in THE_NAMES {
            if text[at..]
                .get(..name.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(name))
            {
                found.push((at, name));
                break;
            }
        }
    }
    found
}

/// The number of the text, or `None` when the text is not a number.
///
/// The number may be written in hexadecimal with a `0x` in front of it.
/// Measured on the binary of v2.0.33: `ahk_id 0x421812`
/// names the same window that `ahk_id 4331538` names.
///
/// The rule is the one of the v1 (source `util.h:464-467` of v1.1.37.02,
/// `ATOU64`): the number is hexadecimal when it starts with a `0x`, and it
/// is decimal otherwise.
pub fn the_number_of(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok();
    }
    text.parse::<i64>().ok()
}

/// The number of the value of `ahk_parent`, the way the fork reads it.
///
/// The source of the v1-H (`util.h:422-468`, `ATOU64`) reads the text that
/// follows the name: the whitespace in front of it is left out, a `0x` in
/// front of a hexadecimal digit makes it hexadecimal, the reading stops at
/// the first character that is not a digit, and a text that holds no digit
/// at all is the nought handle. A negative value wraps the way an unsigned
/// reading of 64 bits does.
pub fn the_parent_number_of(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (negative, rest) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let hexadecimal = rest
        .strip_prefix("0x")
        .or_else(|| rest.strip_prefix("0X"))
        .filter(|digits| digits.starts_with(|character: char| character.is_ascii_hexdigit()));
    let (digits, radix) = match hexadecimal {
        Some(digits) => (digits, 16),
        None => (rest, 10),
    };
    let end = digits
        .find(|character: char| !character.is_digit(radix))
        .unwrap_or(digits.len());
    if end == 0 {
        // No digit at all: the fork reads the nought handle.
        return Some(0);
    }
    let value = u64::from_str_radix(&digits[..end], radix).ok()?;
    Some(if negative {
        (value as i64).wrapping_neg()
    } else {
        value as i64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_without_criteria_is_the_title() {
        let criteria = WindowCriteria::parse("the title of the window");
        assert_eq!(criteria.title, "the title of the window");
        assert_eq!(criteria.class, None);
        assert_eq!(criteria.exe, None);
        assert_eq!(criteria.id, None);
        assert_eq!(criteria.pid, None);
    }

    #[test]
    fn class_is_parsed_and_remaining_text_is_title() {
        let criteria = WindowCriteria::parse("ahk_class Notepad");
        assert_eq!(criteria.class.as_deref(), Some("Notepad"));
        assert_eq!(criteria.title, "");
    }

    #[test]
    fn space_between_criterion_name_and_value_may_be_omitted() {
        let criteria = WindowCriteria::parse("ahk_classNotepad");
        assert_eq!(criteria.class.as_deref(), Some("Notepad"));
        assert_eq!(criteria.title, "");
    }

    #[test]
    fn criterion_value_preserves_internal_spaces() {
        // Measured on the binary of v2.0.33: the class
        // `ahk Test Class` is found by `ahk_class ahk Test Class`.
        let criteria = WindowCriteria::parse("ahk_class ahk Test Class");
        assert_eq!(criteria.class.as_deref(), Some("ahk Test Class"));
        assert_eq!(criteria.title, "");
    }

    #[test]
    fn criterion_value_stops_where_next_criterion_begins() {
        let criteria = WindowCriteria::parse("ahk_class ahk Test Class ahk_pid 42");
        assert_eq!(criteria.class.as_deref(), Some("ahk Test Class"));
        assert_eq!(criteria.pid.as_deref(), Some("42"));
    }

    #[test]
    fn title_before_criterion_is_parsed() {
        let criteria = WindowCriteria::parse("the title ahk_class Notepad");
        assert_eq!(criteria.class.as_deref(), Some("Notepad"));
        assert_eq!(criteria.title, "the title");
    }

    #[test]
    fn extra_space_before_criterion_belongs_to_title() {
        // Measured on the binary of v2.0.33: one space
        // more makes the title not match the window.
        let criteria = WindowCriteria::parse("the title  ahk_class Notepad");
        assert_eq!(criteria.title, "the title ");
    }

    #[test]
    fn criterion_name_is_case_insensitive() {
        // Measured on the binary of v2.0.33: `AHK_CLASS
        // Notepad` finds the same window as `ahk_class Notepad`.
        let criteria = WindowCriteria::parse("AHK_CLASS Notepad");
        assert_eq!(criteria.class.as_deref(), Some("Notepad"));
        assert_eq!(criteria.title, "");
    }

    #[test]
    fn criterion_name_requires_word_boundary() {
        let criteria = WindowCriteria::parse("xxahk_class Notepad");
        assert_eq!(criteria.class, None);
        assert_eq!(criteria.title, "xxahk_class Notepad");
    }

    #[test]
    fn non_numeric_id_matches_no_window() {
        let criteria = WindowCriteria::parse("ahk_id abc");
        assert!(!criteria
            .matches("the title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
    }

    #[test]
    fn executable_criterion_is_parsed() {
        let criteria = WindowCriteria::parse("ahk_exe notepad.exe");
        assert_eq!(criteria.exe.as_deref(), Some("notepad.exe"));
        assert_eq!(criteria.title, "");
    }

    #[test]
    fn id_criterion_is_parsed_in_decimal_and_hexadecimal() {
        assert_eq!(
            the_number_of(WindowCriteria::parse("ahk_id 4331538").id.as_deref().unwrap()),
            Some(4331538)
        );
        assert_eq!(
            the_number_of(WindowCriteria::parse("ahk_id 0x421812").id.as_deref().unwrap()),
            Some(4331538)
        );
        assert_eq!(
            the_number_of(WindowCriteria::parse("ahk_id 0X421812").id.as_deref().unwrap()),
            Some(4331538)
        );
    }

    #[test]
    fn pid_criterion_is_parsed() {
        let criteria = WindowCriteria::parse("ahk_pid 32808");
        assert_eq!(the_number_of(criteria.pid.as_deref().unwrap()), Some(32808));
    }

    #[test]
    fn trailing_space_belongs_to_criterion_value() {
        // Measured on the binary of v2.0.33: `ahk_class
        // Notepad ` does not find the window of the `Notepad`.
        let criteria = WindowCriteria::parse("ahk_class Notepad ");
        assert_eq!(criteria.class.as_deref(), Some("Notepad "));
    }

    #[test]
    fn criterion_without_value_matches_no_window() {
        let criteria = WindowCriteria::parse("ahk_class");
        assert!(!criteria
            .matches("the title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
        let criteria = WindowCriteria::parse("ahk_exe");
        assert!(!criteria
            .matches("the title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
    }

    #[test]
    fn duplicate_criterion_keeps_the_last_value() {
        let criteria = WindowCriteria::parse("ahk_class zzz ahk_class Notepad");
        assert_eq!(criteria.class.as_deref(), Some("Notepad"));
    }

    #[test]
    fn class_matching_is_case_sensitive() {
        let criteria = WindowCriteria::parse("ahk_class Notepad");
        assert!(criteria
            .matches("the title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
        assert!(!criteria
            .matches("the title", "notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
    }

    #[test]
    fn executable_matching_is_case_insensitive() {
        let criteria = WindowCriteria::parse("ahk_exe NOTEPAD.EXE");
        assert!(criteria
            .matches("the title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Exact)
            .unwrap());
    }

    #[test]
    fn id_and_pid_criteria_are_both_checked() {
        let criteria = WindowCriteria::parse("ahk_id 7 ahk_pid 9");
        assert!(criteria
            .matches("the title", "Notepad", "notepad.exe", 7, 9, false, TitleMatch::Exact)
            .unwrap());
        assert!(!criteria
            .matches("the title", "Notepad", "notepad.exe", 7, 8, false, TitleMatch::Exact)
            .unwrap());
    }

    #[test]
    fn criteria_only_text_does_not_constrain_title() {
        let criteria = WindowCriteria::parse("ahk_class Notepad");
        assert!(criteria
            .matches("any title", "Notepad", "notepad.exe", 1, 2, false, TitleMatch::Starts)
            .unwrap());
    }
}
