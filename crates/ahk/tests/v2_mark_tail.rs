//! The tail of the v2 and of the v2.1 that this round carries: the mark `?`
//! written twice, the mark after a spread and the mark on an operand of an
//! operator. The `Length` and the `Count` of the object that the v1 made are
//! in `object_length_count.rs`.
//!
//! Every expectation of this file was measured on the official binaries --
//! the v2.0.33 (`ahk-v2-headless/bin/AutoHotkey64.exe`, `A_AhkVersion` =
//! `2.0.33`) and the v2.1-alpha.39 (`ahk-v2.1-headless/bin/AutoHotkey64.exe`,
//! `A_AhkVersion` = `2.1-alpha.39`) -- run on a desktop of their own, so that
//! the measurement opened nothing on the desktop of the machine. The refusals
//! are the refusals of the load, and the load is the parse: the statement that
//! is measured is inside a function that is never called.
//!
//! # The mark `?` written twice
//!
//! Two question marks that are glued are the `??`, and the `??` is an operator
//! that wants an operand on its right: `y ?? z` loads in both binaries and
//! answers the value of `y` when `y` has one and the value of `z` when it has
//! none. The `??` whose operand is not there -- a bracket, a comma or the end
//! of the script follows it -- is refused by both binaries with "Missing
//! operand." and the text from the operator: `IsSet(y??)`, `x := [y??, 1]`,
//! `x := (y??)` and the `x := y??` that ends the file.
//!
//! The left of the `??` decides which refusal comes first: the v2.0.33 wants a
//! variable there and refuses a value with "Syntax error." before it looks for
//! the operand, and the v2.1-alpha.39 takes an expression that may have no
//! value and refuses the operand that is not there.
//!
//! # The mark `?` on an operand of an operator
//!
//! The mark takes the name of a variable, and the v2.0.33 takes it only when
//! that name is the whole expression that is written before the mark: a
//! variable that is an operand of an operator is refused at the load with
//! "Syntax error." and no text. The v2.1-alpha.39 takes the mark of every
//! expression that may have no value, whatever is written before it.

use ahk::dialect::{self, Dialect};
use ahk::SyntaxError;

/// The lines that every source of this file begins with: the two functions
/// that the cases call, so that a call in a statement is the call of
/// something.
const THE_BASE: &str = "f() {\n}\ng(z) {\n}\n";

/// The line of a statement that is measured inside a function.
const THE_LINE_OF_A_STATEMENT: u32 = 6;

/// The line of the statement that ends the file after a variable was written.
const THE_LINE_OF_A_TAIL: u32 = 6;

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

/// The message of a refusal: the reason, and the text that is named.
fn the_message(reason: &str, text: &str) -> String {
    format!("{reason}\n     Specifically: {text}")
}

/// Whether the script loads.
fn it_loads(source: &str, dialect: &'static dyn Dialect) -> bool {
    ahk::parse_with(source, dialect).is_ok()
}

// ---------------------------------------------------------------------------
// The mark `?` written twice: the `??` whose operand is not there.
// ---------------------------------------------------------------------------

/// Both binaries refuse the `??` whose operand is not there with "Missing
/// operand." and the text from the operator.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: `IsSet(y??)`,
/// `x := [y??, 1]` and `x := (y??)` are refused with the text from the `??`,
/// and so is the `x := y??` that ends the file. The `??` reads the line that
/// comes after it the way every operator does -- the `x := y??` that the
/// `FileAppend(...)` of the next line follows loads.
#[test]
fn the_mark_written_twice_is_the_operator_whose_operand_is_not_there() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for (statement, text) in [
            ("IsSet(y??)", "??)"),
            ("x := [y??, 1]", "??, 1]"),
            ("x := (y??)", "??)"),
        ] {
            let source = the_source_of_a_statement(statement);
            let error = the_refusal(&source, dialect);
            assert_eq!(
                error.message,
                the_message("Missing operand.", text),
                "the statement is {statement}"
            );
            assert_eq!(
                error.line, THE_LINE_OF_A_STATEMENT,
                "the statement is {statement}"
            );
        }
        let source = format!("{THE_BASE}y := 1\nx := y??\n");
        let error = the_refusal(&source, dialect);
        assert_eq!(error.message, the_message("Missing operand.", "??"));
        assert_eq!(error.line, THE_LINE_OF_A_TAIL);
    }
}

/// The left of the `??` decides which refusal comes first.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the v2.0.33 wants
/// a variable on the left of the `??` and refuses a value with "Syntax error."
/// and the text from the operator before it looks for the operand, and the
/// v2.1-alpha.39 takes an expression that may have no value and refuses the
/// operand that is not there with "Missing operand.".
#[test]
fn the_left_of_the_mark_written_twice_decides_which_refusal_comes_first() {
    for statement in ["IsSet(1??)", "IsSet(o.p??)"] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("Syntax error.", "??)"),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message,
            the_message("Missing operand.", "??)"),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}

/// The neighbours of the mark written twice did not move.
///
/// Measured on both binaries: `IsSet(y?)` loads, `IsSet((y)?)` is refused the
/// way the mark of a value is, and `IsSet(y ? 1 : z?)` loads. The `??` with an
/// operand on its right loads, and the `1 ?? 2` of the v2.0.33 is refused with
/// "Syntax error.".
#[test]
fn the_neighbours_of_the_mark_written_twice_did_not_move() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for statement in ["IsSet(y?)", "IsSet(y ? 1 : z?)", "x := y ?? z"] {
            let source = the_source_of_a_statement(statement);
            assert!(
                it_loads(&source, dialect),
                "the statement is {statement}"
            );
        }
        let source = the_source_of_a_statement("IsSet((y)?)");
        let error = the_refusal(&source, dialect);
        let reason = if dialect.the_chain_may_be_skipped() {
            "Unexpected \"?\""
        } else {
            "Syntax error."
        };
        assert_eq!(
            error.message,
            the_message(reason, "?)"),
            "the statement is IsSet((y)?)"
        );
    }
    let source = the_source_of_a_statement("x := 1 ?? 2");
    let error = the_refusal(&source, dialect::v2());
    assert_eq!(error.message, the_message("Syntax error.", "?? 2"));
}

// ---------------------------------------------------------------------------
// The mark `?` after a spread.
// ---------------------------------------------------------------------------

/// The mark that follows the star of a spread is refused at the load by both
/// binaries.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the v2.0.33 reads
/// the mark as the mark of the spread -- a spread is not the name of a
/// variable, so the mark is refused with "Syntax error." and the text from
/// the `?` -- and the v2.1-alpha.39 refuses the star that does not end the
/// argument with "Missing operand." and the text from the star. The shape is
/// the same in the list of the arguments of a call and in the list of the items
/// of an array, and a comma after the mark does not change it.
#[test]
fn the_mark_after_a_spread_is_refused_at_the_load() {
    for (statement, the_text_of_the_v2, the_text_of_the_v2_1) in [
        ("IsSet(a*?)", "?)", "*?)"),
        ("f(a*?)", "?)", "*?)"),
        ("f(a*?, 1)", "?, 1)", "*?, 1)"),
        ("x := [a*?]", "?]", "*?]"),
        ("x := [a*?, 1]", "?, 1]", "*?, 1]"),
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("Syntax error.", the_text_of_the_v2),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message,
            the_message("Missing operand.", the_text_of_the_v2_1),
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}

/// The spread without a mark did not move.
///
/// Measured on both binaries: `IsSet(a*)` and `f(a*)` load, and the load of
/// the script does not see the argument that a spread gives.
#[test]
fn the_spread_without_a_mark_did_not_move() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for statement in ["IsSet(a*)", "f(a*)", "x := [a*]"] {
            let source = the_source_of_a_statement(statement);
            assert!(it_loads(&source, dialect), "the statement is {statement}");
        }
    }
}

// ---------------------------------------------------------------------------
// The mark `?` on an operand of an operator.
// ---------------------------------------------------------------------------

/// The v2.0.33 refuses the mark of a variable that is an operand of an
/// operator with "Syntax error." and no text.
///
/// Measured on the binary of v2.0.33: the mark takes the name of a variable
/// only when that name is the whole expression that is written before it, and
/// a variable that is an operand of an operator is refused at the load with
/// "Syntax error." and nothing after it: `f(y + z?)`, `g(y + z?)`,
/// `g(y * z?)`, `g(y . z?)`, `g(y + z ?)`, `g(-y?)`, `g(!y?)`,
/// `g(y ? 1 : z + w?)`, `x := [y + z?, 1]`, `x := (y + z?)` and `a[y + z?]`.
/// The refusal comes before the arity of the call: the `f(y + z?)` of a
/// function that takes no parameter is refused the same way.
#[test]
fn the_mark_of_an_operand_of_an_operator_is_refused_by_the_v2() {
    for statement in [
        "f(y + z?)",
        "g(y + z?)",
        "g(y * z?)",
        "g(y . z?)",
        "g(y + z ?)",
        "g(-y?)",
        "g(!y?)",
        "g(y ? 1 : z + w?)",
        "x := [y + z?, 1]",
        "x := (y + z?)",
        "a[y + z?]",
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message, "Syntax error.",
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
}

/// The v2.1-alpha.39 takes the mark of an operand of an operator.
///
/// Measured on the binary of v2.1-alpha.39: every shape that the v2.0.33
/// refuses loads, and the arity of the call is the only refusal that is left
/// of the `f(y + z?)` of a function that takes no parameter.
#[test]
fn the_mark_of_an_operand_of_an_operator_is_taken_by_the_v2_1() {
    for statement in [
        "g(y + z?)",
        "g(y * z?)",
        "g(y . z?)",
        "g(y + z ?)",
        "g(-y?)",
        "g(!y?)",
        "g(y ? 1 : z + w?)",
        "x := [y + z?, 1]",
        "x := (y + z?)",
        "a[y + z?]",
    ] {
        let source = the_source_of_a_statement(statement);
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the statement is {statement}"
        );
    }
    let source = the_source_of_a_statement("f(y + z?)");
    let error = the_refusal(&source, dialect::v2_1());
    assert_eq!(
        error.message,
        the_message("Too many parameters passed to function.", "f")
    );
    assert_eq!(error.line, THE_LINE_OF_A_STATEMENT);
}

/// The neighbours of the mark of an operand of an operator did not move.
///
/// Measured on both binaries: the mark of a value that is an operand of an
/// operator names the mark, a mark that an expression follows is the question
/// of a ternary, the brace that closes the function is refused before the
/// mark, the mark at the end of the file is the operand that is not there, and
/// the words of `IsSet` come before the mark.
#[test]
fn the_neighbours_of_the_mark_of_an_operand_did_not_move() {
    // The mark of a value: the operand is not the name of a variable.
    let source = the_source_of_a_statement("g(y + 1?)");
    let error = the_refusal(&source, dialect::v2());
    assert_eq!(error.message, the_message("Syntax error.", "?)"));
    let error = the_refusal(&source, dialect::v2_1());
    assert_eq!(error.message, the_message("Unexpected \"?\"", "?)"));
    // A mark that an expression follows is the question of a ternary.
    for (statement, text) in [
        ("g(y? + z)", "? + z)"),
        ("g(y? + z?)", "? + z?)"),
        ("g(y + z? + 1)", "? + 1)"),
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("A \"?\" is missing its \":\"", text),
            "the statement is {statement}"
        );
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message,
            the_message("Unexpected \"?\"", text),
            "the statement is {statement}"
        );
    }
    // The brace that closes the function comes first.
    for dialect in [dialect::v2(), dialect::v2_1()] {
        let source = the_source_of_a_statement("x := y + z?");
        let error = the_refusal(&source, dialect);
        assert_eq!(
            error.message,
            the_message("Unexpected \"}\"", "x := y + z? }")
        );
    }
    // The mark at the end of the file is the operand that is not there.
    for statement in ["x := y + z?", "x := -y?"] {
        let source = format!("{THE_BASE}{statement}\n");
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("Missing operand.", "?"),
            "the statement is {statement}"
        );
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the statement is {statement}"
        );
    }
    // The words of `IsSet` come before the mark.
    for statement in [
        "IsSet(y + z)",
        "IsSet(y + z?)",
        "IsSet(g(y + z?))",
        "IsSet(-y?)",
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2());
        assert_eq!(
            error.message,
            the_message("IsSet requires a variable.", statement),
            "the statement is {statement}"
        );
    }
    let source = the_source_of_a_statement("IsSet(y + z)");
    let error = the_refusal(&source, dialect::v2_1());
    assert_eq!(
        error.message,
        the_message(
            "IsSet requires a variable or unset expression.",
            "IsSet(y + z)"
        )
    );
    for statement in ["IsSet(y + z?)", "IsSet(g(y + z?))", "IsSet(-y?)"] {
        let source = the_source_of_a_statement(statement);
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the statement is {statement}"
        );
    }
    // The mark of a variable that is the whole expression, and the arm of a
    // ternary.
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for statement in [
            "g(z?)",
            "g(y + z)",
            "IsSet(y ? 1 : z?)",
            "g(y ? 1 : z?)",
            "g(g(z?))",
            "x := a[z?]",
        ] {
            let source = the_source_of_a_statement(statement);
            assert!(it_loads(&source, dialect), "the statement is {statement}");
        }
    }
}
