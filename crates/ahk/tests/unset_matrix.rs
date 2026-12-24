//! The unset-propagation matrix.
//!
//! The "No value was returned." machinery of the v2.1 has two places that
//! throw it -- the evaluation of a node whose value is `unset`
//! (`runtime/eval_expr.rs`, the `UnsetError` of a call that answered `unset`)
//! and the fat arrow (`runtime/exec_stmt.rs`, which reports the unset of its
//! body) -- and the flags around them interact: `the_no_value_is_tolerated`,
//! `last_call_was_blank_return`, `last_call_was_compat_unset`, and the
//! explicit `return unset`.
//!
//! Every cell of this table was measured through the isolated desktop of the
//! oracle hub on 2026-12-20, on three interpreters:
//!
//! - **v2.1**: `v2.1-alpha.40`, running a script whose requirement is
//!   `#Requires AutoHotkey >=2.1-alpha` (the true v2.1 semantics, where a
//!   function that reaches its closing brace answers `unset`).
//! - **compat**: the same `v2.1-alpha.40`, running a script whose requirement
//!   is `#Requires AutoHotkey 2.0` -- the compatibility mode, where the same
//!   function answers a blank text instead.
//! - **v2**: `v2.0.33`, with `#Requires AutoHotkey 2.0`, where `unset` is an
//!   ordinary variable name and the `??` operator does not exist yet.
//!
//! The script of every cell is the script that was measured: the body inside a
//! `try`, with the answer printed as `OK:` and the value, or `ERR:` and the
//! class and the message of the failure, so that a cell pins the whole answer
//! and not only the presence of an error.

use ahk::dialect::Dialect;
use ahk::runtime::Report;
use ahk_testkit::run_in;

/// The answer of a cell.
#[derive(Clone, Copy, Debug)]
enum Answer {
    /// The one line the script printed, when `try` caught nothing.
    Printed(&'static str),
    /// A refusal at the load, and a fragment of the message of it.
    Refused(&'static str),
}

/// A shape of the matrix, and the answer measured on each interpreter.
struct Cell {
    /// The name of the shape, as the measurement named it.
    name: &'static str,
    /// The statements of the auto-execute section, before the report line.
    body: &'static str,
    /// The function definitions the script carries, after the auto-execute.
    defs: &'static str,
    /// Measured on `v2.1-alpha.40`, true v2.1 mode.
    v2_1: Answer,
    /// Measured on `v2.1-alpha.40` with `#Requires AutoHotkey 2.0`.
    compat: Answer,
    /// Measured on `v2.0.33`.
    v2: Answer,
}

const F: &str = "F() {\n}\n";
const G_UNSET: &str = "G() => unset\n";
const R_UNSET: &str = "R() {\n    return unset\n}\n";

/// The one line the report prints, and the expression it prints.
const REPORT: &str = "Type(x) \">\" String(x) \"<\"";

/// The answer a call that answered `unset` gives everywhere but in the
/// `IsSet`, the `??`, and the statement that throws the value away.
const NO_VALUE: Answer = Answer::Printed("ERR:UnsetError:No value was returned.");

const CELLS: &[Cell] = &[
    Cell {
        name: "assign",
        body: "x := F()",
        defs: F,
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Printed("OK:String><"),
    },
    Cell {
        name: "fat_arrow_call",
        body: "x := G()",
        defs: "F() {\n}\nG() => F()\n",
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Printed("OK:String><"),
    },
    Cell {
        name: "fat_arrow_unset",
        body: "x := G()",
        defs: G_UNSET,
        // The fat arrow that names `unset` itself is the second throwing
        // place: it throws in both modes of the alpha.
        v2_1: NO_VALUE,
        compat: NO_VALUE,
        // Measured on v2.0.33: `unset` is not a keyword there, and the body
        // of `G() => unset` is a syntax error at the load.
        v2: Answer::Refused("Syntax error."),
    },
    Cell {
        name: "fat_arrow_coalesce",
        body: "x := G()",
        defs: "F() {\n}\nG() => F() ?? \"d\"\n",
        v2_1: Answer::Printed("OK:String>d<"),
        compat: Answer::Printed("OK:String><"),
        // `??` is an operator of the v2.1: the v2.0.33 refuses the line.
        v2: Answer::Refused("Syntax error."),
    },
    Cell {
        name: "return_call",
        body: "x := R()",
        defs: "F() {\n}\nR() {\n    return F()\n}\n",
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Printed("OK:String><"),
    },
    Cell {
        name: "return_unset",
        body: "x := R()",
        defs: R_UNSET,
        v2_1: NO_VALUE,
        compat: NO_VALUE,
        v2: Answer::Refused("Syntax error."),
    },
    Cell {
        name: "argument",
        body: "x := Use(F())",
        defs: "F() {\n}\nUse(a) {\n    return Type(a)\n}\n",
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:String>String<"),
        v2: Answer::Printed("OK:String>String<"),
    },
    Cell {
        name: "item_of_literal",
        body: "v := [F()], x := v.Length",
        defs: F,
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:Integer>1<"),
        v2: Answer::Printed("OK:Integer>1<"),
    },
    Cell {
        name: "condition",
        body: "if F()\n        x := \"taken\"\n    else\n        x := \"not\"",
        defs: F,
        v2_1: NO_VALUE,
        compat: Answer::Printed("OK:String>not<"),
        v2: Answer::Printed("OK:String>not<"),
    },
    Cell {
        name: "isset",
        body: "x := IsSet(F())",
        defs: F,
        v2_1: Answer::Printed("OK:Integer>0<"),
        compat: Answer::Printed("OK:Integer>1<"),
        // Measured on v2.0.33: the `IsSet` of the 2.0 wants a variable and
        // not an expression, and the line is refused at the load.
        v2: Answer::Refused("IsSet requires a variable."),
    },
    Cell {
        name: "coalesce",
        body: "x := F() ?? \"d\"",
        defs: F,
        v2_1: Answer::Printed("OK:String>d<"),
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Refused("Syntax error."),
    },
    Cell {
        name: "coalesce_chain",
        body: "x := F() ?? F() ?? \"d\"",
        defs: F,
        v2_1: Answer::Printed("OK:String>d<"),
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Refused("Syntax error."),
    },
    Cell {
        name: "statement",
        body: "F()\n    x := \"ran\"",
        defs: F,
        v2_1: Answer::Printed("OK:String>ran<"),
        compat: Answer::Printed("OK:String>ran<"),
        v2: Answer::Printed("OK:String>ran<"),
    },
    Cell {
        name: "coalesce_assign",
        body: "y := (F() ?? \"d\"), x := y",
        defs: F,
        v2_1: Answer::Printed("OK:String>d<"),
        compat: Answer::Printed("OK:String><"),
        v2: Answer::Refused("Syntax error."),
    },
];

/// The source of a cell, under a requirement the caller names.
fn the_source_of_a_cell(cell: &Cell, requirement: &str) -> String {
    format!(
        "{requirement}\ntry {{\n    {}\n    FileAppend \"OK:\" {REPORT} \"`n\", \"*\"\n}} catch as e {{\n    FileAppend \"ERR:\" Type(e) \":\" e.Message \"`n\", \"*\"\n}}\n{}",
        cell.body, cell.defs
    )
}

/// Whether what the run did is what the measurement answered.
fn the_answer_matches(outcome: Result<(Report, ()), String>, expected: Answer) -> Result<(), String> {
    match (outcome, expected) {
        (Ok((report, _)), Answer::Printed(line)) => {
            if !report.ok {
                return Err(format!("the run failed: {:?}", report.error));
            }
            if report.output.len() != 1
                || report.output[0].trim_end_matches('\n') != line.trim_end_matches('\n')
            {
                return Err(format!(
                    "the script printed {:?} and the measurement printed {line:?}",
                    report.output
                ));
            }
            Ok(())
        }
        (Ok((report, _)), Answer::Refused(fragment)) => {
            if report.ok {
                return Err(format!(
                    "the script ran and printed {:?} where the measurement refused the line with {fragment:?}",
                    report.output
                ));
            }
            let error = report.error.clone().unwrap_or_default();
            if !error.contains(fragment) {
                return Err(format!(
                    "the refusal is {error:?} and the measurement refused with {fragment:?}"
                ));
            }
            Ok(())
        }
        (Err(error), Answer::Refused(fragment)) => {
            if error.contains(fragment) {
                Ok(())
            } else {
                Err(format!(
                    "the refusal is {error:?} and the measurement refused with {fragment:?}"
                ))
            }
        }
        (Err(error), Answer::Printed(line)) => Err(format!(
            "the load refused the script ({error:?}) and the measurement printed {line:?}"
        )),
    }
}

/// Whether the cell answers the way the interpreter it names answered.
fn the_cell_answers(cell: &Cell, source: &str, dialect: &'static dyn Dialect, expected: Answer) -> Result<(), String> {
    let outcome = run_in(source, dialect).map(|(report, _)| (report, ()));
    the_answer_matches(outcome, expected).map_err(|why| {
        format!(
            "the cell {} of {} (measured on the interpreter of the cell): {why}",
            cell.name,
            dialect.the_current_interpreter()
        )
    })
}

/// The whole matrix, in the true v2.1 mode, measured on `v2.1-alpha.40`.
#[test]
fn the_unset_of_a_call_propagates_in_the_v2_1_mode_measured_on_alpha_40() {
    for cell in CELLS {
        let source = the_source_of_a_cell(cell, "#Requires AutoHotkey >=2.1-alpha");
        if let Err(why) = the_cell_answers(cell, &source, ahk::dialect::v2_1(), cell.v2_1) {
            panic!("v2.1-alpha.40, true mode: {why}");
        }
    }
}

/// The same matrix in the 2.0 compatibility mode of the same binary.
#[test]
fn the_unset_of_a_call_propagates_in_the_compat_mode_measured_on_alpha_40() {
    for cell in CELLS {
        let source = the_source_of_a_cell(cell, "#Requires AutoHotkey 2.0");
        if let Err(why) = the_cell_answers(cell, &source, ahk::dialect::v2_1(), cell.compat) {
            panic!("v2.1-alpha.40, 2.0 compatibility mode: {why}");
        }
    }
}

/// The same matrix on the v2.0 semantics, measured on `v2.0.33`.
#[test]
fn the_unset_of_a_call_propagates_in_the_v2_0_measured_on_2_0_33() {
    for cell in CELLS {
        let source = the_source_of_a_cell(cell, "#Requires AutoHotkey 2.0");
        if let Err(why) = the_cell_answers(cell, &source, ahk::dialect::v2(), cell.v2) {
            panic!("v2.0.33: {why}");
        }
    }
}
