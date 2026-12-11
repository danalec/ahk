//! The argument of `IsSet` that is not a variable.
//!
//! Every expectation of this file was measured on the official binaries of
//! v2.0.33 and of v2.1-alpha.39, run as `--headless /ErrorStdOut`, with
//! targets that cannot exist on any machine, so that the measurement itself
//! launched nothing. No hotkey is registered by any script of this file, and
//! no script of this file is run: the refusals are the refusals of the load,
//! and the load is the parse.
//!
//! Both binaries refuse the argument that they do not take **at the load**:
//!
//! * the v2.0.33 takes a variable and the forms that name one -- `y`, `%y%`,
//!   `(y)`, `this` and `y?` -- and refuses everything else with "IsSet
//!   requires a variable.";
//! * the v2.1-alpha.39 takes a variable or an expression that may have no
//!   value -- the member, the item, the call, the assignment, the word `unset`
//!   and the reference of a member -- and refuses everything else with "IsSet
//!   requires a variable or unset expression.".
//!
//! The text that follows "Specifically:" is the source of the statement, from
//! the `IsSet` of the call that is refused to the end of the line: the comment
//! of the line is not a part of it, the spaces that the script wrote are kept,
//! a line that continues the statement is joined with a space, and the `IsSet`
//! that is named is the one whose argument is refused -- the inner one of
//! `IsSet(IsSet(1))`.

use ahk::dialect::{self, Dialect};
use ahk::SyntaxError;

/// The reason of the v2.0.33.
const THE_REASON_OF_THE_V2: &str = "IsSet requires a variable.";

/// The reason of the v2.1-alpha.39.
const THE_REASON_OF_THE_V2_1: &str = "IsSet requires a variable or unset expression.";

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

/// The refusal of the argument of a call that stands alone, for the dialect
/// that is asked for.
fn the_refusal_of_the_argument(argument: &str, dialect: &'static dyn Dialect, reason: &str) {
    let source = format!("IsSet({argument})\n");
    let error = the_refusal(&source, dialect);
    assert_eq!(
        error.message,
        the_message(reason, &format!("IsSet({argument})")),
        "the argument is {argument}"
    );
    assert_eq!(error.line, 1, "the argument is {argument}");
}

// ---------------------------------------------------------------------------
// The v2.0.33: the argument is a variable.
// ---------------------------------------------------------------------------

/// The v2.0.33 refuses the argument that is not a variable, at the load.
#[test]
fn the_v2_refuses_the_argument_that_is_not_a_variable() {
    for argument in [
        "o.p", "a[1]", "&y", "unset", "1", "1+1", "\"y\"", "y.z", "f()", "y := 1", "y++", "!y",
    ] {
        the_refusal_of_the_argument(argument, dialect::v2(), THE_REASON_OF_THE_V2);
    }
}

/// The v2.0.33 refuses every other form that is not the name of a variable.
#[test]
fn the_v2_refuses_the_rest_of_the_forms_that_are_not_a_variable() {
    for argument in [
        "o.p.q",
        "a[1][2]",
        "y[1]",
        "y.1",
        "x.y",
        "f().p",
        "o.p()",
        "y()",
        "o.p := 1",
        "a[1] := 1",
        "a[1][2] := 1",
        "o.p += 1",
        "a[1] += 1",
        "o.p .= 1",
        "y := 1 + 1",
        "(y := 1)",
        "%y% := 1",
        "%y% += 1",
        "%y%.z",
        "y--",
        "++y",
        "-y",
        "-1",
        "not y",
        "y += 1",
        "y .= 1",
        "y[1]++",
        "o.p++",
        "(1)",
        "true",
        "false",
        "y + 1",
        "y ? 1 : 2",
        "y && 1",
        "y . \"z\"",
        "y is Integer",
        "&x",
        "&(y)",
        "&y := 1",
        "new Map()",
        "[]",
        "{}",
        "IsSet(y)",
        "unset.x",
        "unset[1]",
    ] {
        the_refusal_of_the_argument(argument, dialect::v2(), THE_REASON_OF_THE_V2);
    }
}

/// The v2.0.33 takes the variable and the forms that name one.
#[test]
fn the_v2_takes_a_variable_and_the_forms_that_name_one() {
    for argument in ["y", "%y%", "(y)", "this", "y?"] {
        let source = format!("IsSet({argument})\n");
        assert!(it_loads(&source, dialect::v2()), "the argument is {argument}");
    }
}

/// The word `unset` is not the name of a variable for the v2.0.33, whatever
/// the spelling is and whatever the parenthesis around it are.
#[test]
fn the_v2_refuses_the_word_unset_in_any_spelling() {
    for argument in ["unset", "UNSET", "Unset", "(unset)", "((unset))"] {
        the_refusal_of_the_argument(argument, dialect::v2(), THE_REASON_OF_THE_V2);
    }
}

/// The v2.0.33 takes the spread of an argument and a function, which the load
/// of the binary does not refuse -- the refusal of the spread is the one of
/// the run, and a function is a value.
#[test]
fn the_v2_loads_the_spread_and_the_function() {
    for argument in ["a*", "(x) => x"] {
        let source = format!("IsSet({argument})\n");
        assert!(it_loads(&source, dialect::v2()), "the argument is {argument}");
    }
}

// ---------------------------------------------------------------------------
// The v2.1-alpha.39: the argument is a variable or an unset expression.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 refuses the argument that is neither a variable nor an
/// expression that may have no value, at the load.
#[test]
fn the_v21_refuses_the_argument_that_is_not_a_variable_or_an_unset_expression() {
    for argument in ["&y", "1", "1+1", "\"y\"", "y++", "!y"] {
        the_refusal_of_the_argument(argument, dialect::v2_1(), THE_REASON_OF_THE_V2_1);
    }
}

/// The v2.1-alpha.39 refuses every other form that is neither a variable nor
/// an expression that may have no value.
#[test]
fn the_v21_refuses_the_rest_of_the_forms_that_may_not_be_unset() {
    for argument in [
        "y--",
        "++y",
        "-y",
        "-1",
        "not y",
        "y += 1",
        "y .= 1",
        "%y% += 1",
        "(1)",
        "true",
        "false",
        "y[1]++",
        "o.p++",
        "y + 1",
        "y ? 1 : 2",
        "y && 1",
        "y . \"z\"",
        "y is Integer",
        "&x",
        "&(y)",
        "&y := 1",
        "new Map()",
    ] {
        the_refusal_of_the_argument(argument, dialect::v2_1(), THE_REASON_OF_THE_V2_1);
    }
}

/// The v2.1-alpha.39 takes the forms that the v2.0.33 refuses and that may
/// have no value.
#[test]
fn the_v21_takes_the_forms_that_may_have_no_value() {
    for argument in [
        "o.p", "a[1]", "unset", "y.z", "f()", "y := 1",
    ] {
        let source = format!("IsSet({argument})\n");
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the argument is {argument}"
        );
    }
}

/// The v2.1-alpha.39 takes every other form that may have no value.
#[test]
fn the_v21_takes_the_rest_of_the_forms_that_may_have_no_value() {
    for argument in [
        "o.p.q",
        "a[1][2]",
        "y[1]",
        "y.1",
        "x.y",
        "o.p[1]",
        "o.%y%",
        "f().p",
        "o.p()",
        "y()",
        "y(1)",
        "o.p := 1",
        "a[1] := 1",
        "a[1][2] := 1",
        "o.p += 1",
        "a[1] += 1",
        "o.p .= 1",
        "y := 1 + 1",
        "(y := 1)",
        "%y% := 1",
        "(unset)",
        "unset.x",
        "unset[1]",
        "y?",
        "o.p?",
        "f()?",
        "unset?",
        "%y%",
        "%A_ScriptDir%",
        "%1%",
        "&o.p",
        "&o?.p",
        "&(o.p)",
        "&o.missing",
        "&o.p.q",
        "[]",
        "{}",
        "(x) => x",
        "a*",
        "y",
        "this",
        "A_ScriptDir",
        "IsSet(y)",
    ] {
        let source = format!("IsSet({argument})\n");
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the argument is {argument}"
        );
    }
}

/// The word `unset` is a name that the v2.1-alpha.39 takes, whatever the
/// spelling is.
#[test]
fn the_v21_takes_the_word_unset_in_any_spelling() {
    for argument in ["unset", "UNSET", "Unset", "(unset)"] {
        let source = format!("IsSet({argument})\n");
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the argument is {argument}"
        );
    }
}

// ---------------------------------------------------------------------------
// The text that the refusal names.
// ---------------------------------------------------------------------------

/// The text that follows "Specifically:" is the source of the statement, from
/// the `IsSet` that is refused to the end of the line.
#[test]
fn the_refusal_names_the_rest_of_the_line_from_the_isset() {
    let cases = [
        // The call alone is the whole text.
        ("IsSet(1)\n", "IsSet(1)", 1),
        // The text begins at the `IsSet`, and the assignment before it is not
        // a part of it.
        ("x := IsSet(1)\n", "IsSet(1)", 1),
        // The call that holds it and the tail of the line are a part of it.
        (
            "FileAppend(IsSet(1), \"*\")\n",
            "IsSet(1), \"*\")",
            1,
        ),
        (
            "FileAppend(IsSet(1), \"*\") + 1\n",
            "IsSet(1), \"*\") + 1",
            1,
        ),
        // The comment of the line is not a part of it.
        (
            "FileAppend(IsSet(1), \"*\") ; a comment\n",
            "IsSet(1), \"*\")",
            1,
        ),
        // The spaces that the script wrote are kept.
        (
            "FileAppend(IsSet( 1 ), \"*\")\n",
            "IsSet( 1 ), \"*\")",
            1,
        ),
        // The text begins at the first `IsSet` of the line.
        (
            "FileAppend(IsSet(1) IsSet(2), \"*\")\n",
            "IsSet(1) IsSet(2), \"*\")",
            1,
        ),
        // The `IsSet` that is named is the one whose argument is refused.
        (
            "FileAppend(IsSet(IsSet(1)), \"*\")\n",
            "IsSet(1)), \"*\")",
            1,
        ),
        // A line that continues the statement is joined with a space.
        (
            "FileAppend(IsSet(\n    1), \"*\")\n",
            "IsSet( 1), \"*\")",
            1,
        ),
        (
            "x := IsSet(\n    1)\n",
            "IsSet( 1)",
            1,
        ),
        // The line of the refusal is the line of the `IsSet`.
        (
            "h() {\n    return IsSet(1)\n}\nFileAppend(h(), \"*\")\n",
            "IsSet(1)",
            2,
        ),
    ];
    for (source, text, line) in cases {
        for (reason, dialect) in [
            (THE_REASON_OF_THE_V2, dialect::v2()),
            (THE_REASON_OF_THE_V2_1, dialect::v2_1()),
        ] {
            let error = the_refusal(source, dialect);
            assert_eq!(error.message, the_message(reason, text), "the script is\n{source}");
            assert_eq!(error.line, line, "the script is\n{source}");
        }
    }
}

/// The number of the arguments is asked before the argument is: a call that
/// takes two of them is refused with the words of the arity, and the load of
/// the tree already refuses it.
#[test]
fn the_number_of_the_arguments_is_asked_before_the_argument() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        let error = the_refusal("IsSet(1, 2)\n", dialect);
        assert!(
            error.message.starts_with("Too many parameters passed to function."),
            "the message is {}",
            error.message
        );
    }
}
