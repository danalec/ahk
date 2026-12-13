//! The question that is missing its colon, the colon that is left over, and
//! the brace that comes on the line after the line of the mark.
//!
//! Every expectation of this file was measured on the official binaries --
//! the v2.0.33 and the v2.1-alpha.39 -- run headless
//! (`--headless /ErrorStdOut`) on scripts that never run: the refusals are the
//! refusals of the load, and the load is the parse.
//!
//! * The dialect that takes the mark of what may have no value -- the
//!   v2.1-alpha.39 -- answers `Unexpected "?"` where the v2.0.33 answers that
//!   the `?` is missing its `:`. The text that is named is the same: the rest
//!   of the line from the question mark.
//! * The colon that is left over after a value is `Unexpected ":"` and no
//!   text under the v2.1-alpha.39, and `This operator's left operand must not
//!   be unset.` with the rest of the line from the colon when the value that
//!   comes before it may have no value. The v2.0.33 answers that the `:` is
//!   missing its `?`.
//! * The brace that comes on the line after the line of the mark is not a
//!   bracket that the mark takes: both binaries answer `Unexpected "}"` and
//!   the statement that holds the mark and the brace.

use ahk::dialect::{self, Dialect};
use ahk::SyntaxError;

/// The lines that every source of this file begins with: the two functions
/// that the cases call, so that a call in a statement is the call of
/// something.
const THE_BASE: &str = "f() {\n}\ng(z) {\n}\n";

/// The line of a statement that is measured inside a function.
const THE_LINE_OF_A_STATEMENT: u32 = 6;

/// The line of a statement that ends the file.
const THE_LINE_OF_A_TAIL: u32 = 5;

/// The source of a statement that is measured inside a function that is never
/// called.
fn the_source_of_a_statement(statement: &str) -> String {
    format!("{THE_BASE}q() {{\n{statement}\n}}\n")
}

/// The source of a statement that ends a line.
fn the_source_of_a_tail(statement: &str) -> String {
    format!("{THE_BASE}{statement}\n")
}

/// The source of a statement whose brace closes on the line that comes after
/// it.
///
/// The statement is on the line 6, and the brace that closes the function is
/// alone on the line 7.
fn the_source_of_a_brace_on_the_next_line(statement: &str) -> String {
    format!("{THE_BASE}h() {{\n{statement}\n}}\n")
}

/// The refusal of the load of a script that has to be refused.
fn the_refusal(source: &str, dialect: &'static dyn Dialect) -> SyntaxError {
    match ahk::parse_with(source, dialect) {
        Ok(_) => panic!("the script loads and a refusal was expected:\n{source}"),
        Err(error) => error,
    }
}

/// The message of a refusal: the reason, and the text that is named.
fn the_message(reason: &str, text: &str) -> String {
    format!("{reason}\n     Specifically: {text}")
}

// ---------------------------------------------------------------------------
// The question that is missing its colon.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 answers `Unexpected "?"` where the v2.0.33 answers that
/// the `?` is missing its `:`.
#[test]
fn the_v2_1_answers_an_unexpected_question_where_the_v2_answers_a_missing_colon() {
    for (statement, text) in [
        ("x := 1 ? 2", "? 2"),
        ("x := y ? 1", "? 1"),
        ("x := y? + 1", "? + 1"),
        ("x := y?1", "?1"),
    ] {
        let source = the_source_of_a_tail(statement);
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message,
            the_message("Unexpected \"?\"", text),
            "the statement is {statement}"
        );
        assert_eq!(error.line, THE_LINE_OF_A_TAIL, "the statement is {statement}");

        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("A \"?\" is missing its \":\"", text),
            "the statement is {statement}"
        );
        assert_eq!(error.line, THE_LINE_OF_A_TAIL, "the statement is {statement}");
    }
}

/// The ternary that has its colon is not a question that is missing anything.
#[test]
fn the_ternary_that_has_its_colon_loads() {
    for statement in ["x := y ? 1 : 2", "x := y? + 1 : 2"] {
        let source = the_source_of_a_tail(statement);
        for dialect in [dialect::v2(), dialect::v2_1()] {
            assert!(
                ahk::parse_with(&source, dialect).is_ok(),
                "the statement is {statement}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// The colon that is left over.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 answers that the left operand of the operator must not be
/// unset when the value that comes before the colon may have no value, and
/// `Unexpected ":"` when it may not.
#[test]
fn the_v2_1_answers_the_colon_that_is_left_over() {
    for statement in [
        "x := y? : 1",
        "x := o.p? : 1",
        "x := f()? : 1",
        "x := (y?) : 1",
        "x := unset : 1",
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message,
            the_message("This operator's left operand must not be unset.", ": 1"),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }

    for statement in ["x := y : 1", "x := 1 : 2"] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message, "Unexpected \":\"",
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}

/// The v2.0.33 answers that the `:` is missing its `?`.
#[test]
fn the_v2_answers_the_colon_that_is_left_over() {
    for statement in ["x := y? : 1", "x := y : 1", "x := 1 : 2"] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message, "A \":\" is missing its \"?\"",
            "the statement is {statement}"
        );
    }
}

// ---------------------------------------------------------------------------
// The brace that comes on the line after the line of the mark.
// ---------------------------------------------------------------------------

/// A brace that comes on the line after the line of the mark is not a bracket
/// that the mark takes: both binaries go on looking for the operand of the
/// `?` and refuse the brace.
#[test]
fn a_brace_on_the_next_line_is_not_a_bracket_that_the_mark_takes() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for statement in ["x := y?", "x := 1?", "x := o.p?", "x := f()?", "x := &y?"] {
            let source = the_source_of_a_brace_on_the_next_line(statement);
            let error = the_refusal(&source, dialect);
            assert_eq!(
                error.message,
                the_message("Unexpected \"}\"", &format!("{statement} }}")),
                "the statement is {statement}"
            );
            assert_eq!(
                error.line, THE_LINE_OF_A_STATEMENT,
                "the statement is {statement}"
            );
        }
    }
}

/// The mark that ends the file is not followed by a brace: the v2.1-alpha.39
/// takes it and the v2.0.33 refuses it.
#[test]
fn the_mark_that_ends_the_file_has_no_brace_after_it() {
    let source = the_source_of_a_tail("x := y?");
    assert!(ahk::parse_with(&source, dialect::v2_1()).is_ok());
    let error = the_refusal(&source, dialect::v2());
    assert_eq!(error.message, the_message("Missing operand.", "?"));
}
