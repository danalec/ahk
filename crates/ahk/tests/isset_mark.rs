//! The argument of `IsSet` that carries a mark `?`, and the ternary that is
//! the argument of it.
//!
//! Every expectation of this file was measured on the official binaries --
//! the v2.0.33 and the v2.1-alpha.39 -- run headless
//! (`--headless /ErrorStdOut`) on scripts that never run: the refusals are the
//! refusals of the load, and the load is the parse.
//!
//! The argument of `IsSet` that carries a mark is the operand of the mark, and
//! not the expression that is written before it: the mark of `y + z?` is the
//! mark of `z`, the mark of `y is Integer?` is the mark of `Integer`, and the
//! mark of `-y?` is the mark of `y`. The v2.1-alpha.39 takes every argument
//! whose operand of the mark may have no value; the v2.0.33 takes the argument
//! whose operand of the mark is the name of a variable.
//!
//! The ternary is the operand of its other arm: the `IsSet(y ? 1 : z)` and the
//! `IsSet(y ? 1 : z?)` are taken by both binaries, and the `IsSet(y ? 1 : 2)`
//! is not.

use ahk::dialect::{self, Dialect};
use ahk::SyntaxError;

/// The lines that every source of this file begins with: the two functions
/// that the cases call, so that a call in a statement is the call of
/// something.
const THE_BASE: &str = "f() {\n}\ng(z) {\n}\n";

/// The line of a statement that is measured inside a function.
const THE_LINE_OF_A_STATEMENT: u32 = 6;

/// The source of a statement that is measured inside a function that is never
/// called.
///
/// The refusal of such a source is the refusal of the parse, and nothing of
/// the statement runs in the binary that is measured: the function is only
/// defined. The statement is on the line 6.
fn the_source_of_a_statement(statement: &str) -> String {
    format!("{THE_BASE}q() {{\n{statement}\n}}\n")
}

/// The refusal of the load of a script that has to be refused.
fn the_refusal(source: &str, dialect: &'static dyn Dialect) -> SyntaxError {
    match ahk::parse_with(source, dialect) {
        Ok(_) => panic!("the script loads and a refusal was expected:\n{source}"),
        Err(error) => error,
    }
}

/// Whether the script loads.
fn it_loads(source: &str, dialect: &'static dyn Dialect) -> bool {
    ahk::parse_with(source, dialect).is_ok()
}

// ---------------------------------------------------------------------------
// The v2.1-alpha.39: the argument whose mark is the mark of its operand.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 takes the argument of `IsSet` whose mark is the mark of
/// an operand that may have no value.
#[test]
fn the_v2_1_takes_the_argument_whose_mark_is_the_mark_of_its_operand() {
    for statement in [
        "IsSet(-y?)",
        "IsSet(!y?)",
        "IsSet(not y?)",
        "IsSet(++y?)",
        "IsSet(y + z?)",
        "IsSet(y is Integer?)",
        "IsSet(new Map()?)",
        "IsSet(y ? 1 : z?)",
        "IsSet((x) => x?)",
    ] {
        let source = the_source_of_a_statement(statement);
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the statement is {statement}"
        );
    }
}

/// The v2.0.33 refuses the argument whose mark is the mark of an operand that
/// is not the name of a variable: the reason is the one of the argument of
/// `IsSet`, and the text that is named is the source from the `IsSet`.
#[test]
fn the_v2_refuses_the_argument_whose_mark_is_the_mark_of_its_operand() {
    for statement in [
        "IsSet(-y?)",
        "IsSet(!y?)",
        "IsSet(not y?)",
        "IsSet(++y?)",
        "IsSet(y + z?)",
        "IsSet(y is Integer?)",
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            format!("IsSet requires a variable.\n     Specifically: {statement}"),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}

// ---------------------------------------------------------------------------
// The ternary that is the argument of `IsSet`.
// ---------------------------------------------------------------------------

/// Both binaries take the ternary whose other arm may have no value, and
/// refuse the one whose other arm is a value that is written.
#[test]
fn the_ternary_is_the_operand_of_its_other_arm() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for statement in ["IsSet(y ? 1 : z)", "IsSet(y ? 1 : z?)"] {
            let source = the_source_of_a_statement(statement);
            assert!(
                it_loads(&source, dialect),
                "the statement is {statement}"
            );
        }
        let statement = "IsSet(y ? 1 : 2)";
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect);
        let reason = if dialect.the_chain_may_be_skipped() {
            "IsSet requires a variable or unset expression."
        } else {
            "IsSet requires a variable."
        };
        assert_eq!(
            error.message,
            format!("{reason}\n     Specifically: {statement}"),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}
