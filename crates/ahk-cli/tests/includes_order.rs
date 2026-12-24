// SPDX-License-Identifier: AGPL-3.0-only
//! The refusal that comes first: a directive that is not a directive, and an
//! include that cannot be opened.
//!
//! Measured on the binaries of v1.1.37.02, of v2.0.33 and of v2.1-alpha.39:
//! the refusal that is reported is the first one by the order of the lines.
//! The `#NoSuchDirective` of the line 1 and the `#Include missing.ahk` of the
//! line 2 are refused with
//!
//! ```text
//! This line does not contain a recognized action.
//!      Specifically: #NoSuchDirective
//! ```
//!
//! and with the line 1, and the include that comes first is the one that is
//! reported. The refusals of the expression do not come before the include:
//! the `if (1` of the line 1 is refused with `Missing ")"` only when the
//! includes are resolved, and the include of the line 2 is what the reference
//! reports.

use std::path::Path;

use ahk::dialect::{self, Dialect};
use ahk_cli::includes::resolve_includes;

/// The refusal of the includes of a source, and the line it is in.
fn the_refusal_of(source: &str, dialect: &'static dyn Dialect) -> Option<(String, u32)> {
    match resolve_includes(source, Path::new("."), None, &mut Vec::new(), dialect) {
        Ok(_) => None,
        Err(refusal) => Some((refusal.message, refusal.line)),
    }
}

/// The name of a file that is not there, and that no machine of the test has.
const A_FILE_THAT_IS_NOT_THERE: &str = "a-file-that-is-not-there.ahk";

/// The directive that is not a directive comes before the include that
/// cannot be opened.
#[test]
fn a_directive_that_is_not_one_comes_before_an_include_that_cannot_be_opened() {
    let source = format!("#NoSuchDirective\n#Include \"{A_FILE_THAT_IS_NOT_THERE}\"\n");
    for dialect in [dialect::v1(), dialect::v2(), dialect::v2_1()] {
        let (message, line) = the_refusal_of(&source, dialect).expect("the script is refused");
        assert_eq!(line, 1, "the dialect is refused with the line of the directive");
        assert_eq!(
            message,
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            "the refusal is the one of the directive"
        );
    }
}

/// The include that comes first is the one that is reported.
#[test]
fn the_include_that_comes_first_is_the_one_that_is_reported() {
    let source = format!("#Include \"{A_FILE_THAT_IS_NOT_THERE}\"\n#NoSuchDirective\n");
    for dialect in [dialect::v1(), dialect::v2(), dialect::v2_1()] {
        let (message, line) = the_refusal_of(&source, dialect).expect("the script is refused");
        assert_eq!(line, 1, "the line is the one of the include");
        assert!(
            message.starts_with("#Include file "),
            "the refusal is the one of the include: {message}"
        );
    }
}

/// The refusal of an expression does not come before the include: the
/// reference resolves the includes first, and the `Missing ")"` of the line 1
/// is not what it reports.
#[test]
fn the_refusal_of_an_expression_does_not_come_before_the_include() {
    let source = format!("if (1\n#Include \"{A_FILE_THAT_IS_NOT_THERE}\"\n");
    for dialect in [dialect::v1(), dialect::v2(), dialect::v2_1()] {
        let (message, line) = the_refusal_of(&source, dialect).expect("the script is refused");
        assert_eq!(line, 2, "the line is the one of the include");
        assert!(
            message.starts_with("#Include file "),
            "the refusal is the one of the include: {message}"
        );
    }
}

/// The v1 names the include that cannot be opened with the name as the script
/// wrote it, quotes included.
///
/// Measured on the binary of v1.1.37.02 (`scripts/v1-refusal-order-probes/`,
/// read with `read-the-dialog.py`): the `#Include "a-file-that-is-not-there.ahk"`
/// of the line 1 is refused with
///
/// ```text
/// Error at line 1.
///
/// #Include file ""a-file-that-is-not-there.ahk"" cannot be opened.
/// ```
///
/// which is the text of the tree exactly, the doubled quote included: the
/// quotes of the name are a part of the name that the refusal prints, and the
/// refusal puts its own pair around it.
#[test]
fn the_v1_names_the_include_that_cannot_be_opened_with_its_quotes() {
    let source = format!("#Include \"{A_FILE_THAT_IS_NOT_THERE}\"\n#NoSuchDirective\n");
    let (message, line) = the_refusal_of(&source, dialect::v1()).expect("the script is refused");
    assert_eq!(line, 1, "the line is the one of the include");
    assert_eq!(
        message,
        format!("#Include file \"\"{A_FILE_THAT_IS_NOT_THERE}\"\" cannot be opened."),
        "the quotes of the name are a part of the name"
    );
}

/// A directive that is not one that comes after a code line is reported, and
/// the include of the line after it is not: the directive is the first
/// refusal by the order of the lines.
///
/// Measured on the binary of v1.1.37.02 (`scripts/v1-refusal-order-probes/`,
/// read with `read-the-dialog.py`): the `FileAppend` of the line 1, the
/// `#NoSuchDirective` of the line 2 and the `#Include` of the line 3 are
/// refused with the directive and with the line 2.
#[test]
fn a_directive_after_a_code_line_comes_before_the_include_after_it() {
    let source = format!(
        "FileAppend, % \"marker`n\", *\n#NoSuchDirective\n#Include \"{A_FILE_THAT_IS_NOT_THERE}\"\n"
    );
    let (message, line) = the_refusal_of(&source, dialect::v1()).expect("the script is refused");
    assert_eq!(line, 2, "the line is the one of the directive");
    assert_eq!(
        message,
        "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
        "the refusal is the one of the directive"
    );
}

