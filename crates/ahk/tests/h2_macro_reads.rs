//! The reads of a `macro` of the v2-H: a name read inside an expression of a
//! macro answers the global of the name, the way the release does.
//!
//! **Measured on the release of the v2-H** (`scripts/contract-close-probes`,
//! the fourteen probes `x-macro-*` and the answer beside each one, and the
//! probe `y-macro-bare-return`):
//!
//! * `x-macro-compound` -- a macro that appends to the variable of the caller
//!   and reads it again answers `M||before!`: the write is the `v` of the
//!   caller, and the read of the expression is the global `v`, which the
//!   script has not.
//! * `x-macro-global-and-local` -- `M|GLOBAL|local`: the read is the global
//!   of the name, and not the local of the caller that has the same name,
//!   where the tree answered `M|local|local`.
//! * `x-macro-global-write` -- `M||G!`: a name the macro writes is read as
//!   the empty text, and the write is the global.
//! * `x-macro-param-write` -- `x||before`: a parameter is read where the
//!   macro wrote it.
//! * `x-macro-read-before-write`, `x-macro-read-twice` -- `M||`: the reads
//!   of the expression of the assignment are the global as well.
//! * `x-macro-simple-same` (`M|||changed|W`), `x-macro-simple-other`
//!   (`M|||before|new`), `x-macro-expr-same` (`M||ab`),
//!   `x-macro-expr-other` (`M|||before|xy`), `x-macro-new-variable`
//!   (`M|||before`), `x-macro-read-two` (`M|||before`) and
//!   `x-macro-write-twice` (`M|||before!?`) -- the same two rules, with the
//!   variables of the caller read where the caller reads them.
//!
//! Two reads are the variable of the caller: the right side of an
//! assignment to the name (`v := v "!"` appends to the `v` of the caller,
//! which is how `x-macro-write-twice` reaches `before!?`), and the value of
//! a `return` that is the name alone (`y-macro-bare-return` answers
//! `before`, and so does `x-macro-simple-return-after-write`). The `local`
//! that the macro declares is the variable of the caller as well, which is
//! what `h_macro.rs` pins.
//!
//! The rule is the body of the macro alone: a function that the macro calls
//! reads its own variables (`y-macro-nested-read` answers `M|h`, where the
//! `v` of the helper is its local and not the global of the macro rule).

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: a macro does not ask it.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Machine for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

/// Run a script of the dialect, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake;
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The answer of the one line the script appends.
fn the_answer(source: &str) -> String {
    let report = run(source, ahk::dialect::h2()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.len(), 1, "{:?}", report.output);
    report.output[0].clone()
}

#[test]
fn a_read_of_a_name_that_the_macro_writes_is_the_global_of_the_name() {
    // `x-macro-compound`: the macro appends to the `v` of the caller and
    // reads it again. The write is the `v` of the caller, and the read of
    // the expression answers the global `v`, which the script has not.
    let source = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " v .= \"!\"\n",
        " return p \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(source), "M||before!");
    // `x-macro-expr-same`: the write of an expression that does not read the
    // name is the `v` of the caller, and the read after it is the empty one.
    let same = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " v := \"a\" \"b\"\n",
        " return p \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(same), "M||ab");
}

#[test]
fn a_global_of_the_script_wins_over_the_local_of_the_caller() {
    // `x-macro-global-and-local`: the release answers the global `g` of the
    // script and not the local `g` of the caller.
    let source = concat!(
        "g := \"GLOBAL\"\n",
        "caller() {\n",
        " local g\n",
        " g := \"local\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" g\n",
        "}\n",
        "macro mid(p) {\n",
        " return p \"|\" g\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(source), "M|GLOBAL|local");
}

#[test]
fn the_read_of_a_global_that_the_macro_wrote_is_empty() {
    // `x-macro-global-write`: the write of the macro is the global `g`, and
    // the read of the expression that follows it answers the empty text --
    // the read is not the cell the write went to.
    let source = concat!(
        "g := \"G\"\n",
        "macro mid(p) {\n",
        " g := g \"!\"\n",
        " return p \"|\" g\n",
        "}\n",
        "FileAppend(mid(\"M\") \"|\" g, \"*\")\n",
    );
    assert_eq!(the_answer(source), "M||G!");
}

#[test]
fn a_parameter_is_read_where_the_macro_wrote_it() {
    // `x-macro-param-write`: the parameter is the macro's own, and the name
    // of the caller that the macro does not have is the global of it.
    let source = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " p := \"x\"\n",
        " return p \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(source), "x||before");
}

#[test]
fn the_right_side_of_an_assignment_reads_the_caller_and_the_rest_is_empty() {
    // `x-macro-read-before-write` and `x-macro-read-twice`: the reads of the
    // expression of the assignment answer the global `v`, which is empty.
    let before = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " return mid(\"M\")\n",
        "}\n",
        "macro mid(p) {\n",
        " r1 := v\n",
        " v := v \"!\"\n",
        " return p \"|\" r1 \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(before), "M||");
    let twice = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " return mid(\"M\")\n",
        "}\n",
        "macro mid(p) {\n",
        " v := v \"!\"\n",
        " return p \"|\" v \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(twice), "M||");
    // `x-macro-write-twice`: the right side of an assignment to `v` reads
    // the `v` of the caller, so the two writes reach `before!?`, and the
    // reads of the return are the empty text.
    let chained = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " v := v \"!\"\n",
        " r1 := v\n",
        " v := v \"?\"\n",
        " return p \"|\" r1 \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(chained), "M|||before!?");
}

#[test]
fn the_name_that_the_macro_wrote_is_empty_beside_the_names_of_the_caller() {
    // `x-macro-simple-same`, `x-macro-simple-other`, `x-macro-expr-other`
    // and `x-macro-new-variable`: the expression of the macro reads the
    // global of each name, and the caller reads its own variables after the
    // call, with the writes of the macro in them.
    let same = concat!(
        "caller() {\n",
        " local v, w\n",
        " v := \"before\"\n",
        " w := \"W\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v \"|\" w\n",
        "}\n",
        "macro mid(p) {\n",
        " v := \"changed\"\n",
        " return p \"|\" v \"|\" w\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(same), "M|||changed|W");
    let other = concat!(
        "caller() {\n",
        " local v, w\n",
        " v := \"before\"\n",
        " w := \"W\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v \"|\" w\n",
        "}\n",
        "macro mid(p) {\n",
        " w := \"x\" \"y\"\n",
        " return p \"|\" v \"|\" w\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(other), "M|||before|xy");
    let created = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " w := \"new\"\n",
        " return p \"|\" w \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(created), "M|||before");
}

#[test]
fn a_read_of_two_names_of_the_caller_is_empty() {
    // `x-macro-read-two`: the macro writes nothing, and both reads of the
    // name of the caller answer the empty text.
    let source = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " return p \"|\" v \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(source), "M|||before");
}

#[test]
fn a_bare_return_of_a_name_of_the_caller_is_that_variable() {
    // `y-macro-bare-return`: a `return v` that is the name alone answers the
    // variable of the caller, not the global.
    let bare = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " return mid(\"M\")\n",
        "}\n",
        "macro mid(p) {\n",
        " return v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(bare), "before");
    // `x-macro-simple-return-after-write`: the `w` of the caller keeps the
    // write of the macro, and the bare return still answers the `v` of the
    // caller.
    let after = concat!(
        "caller() {\n",
        " local v, w\n",
        " v := \"before\"\n",
        " w := \"W\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v \"|\" w\n",
        "}\n",
        "macro mid(p) {\n",
        " w := \"new\"\n",
        " return v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(after), "before|before|new");
}

#[test]
fn a_function_that_the_macro_calls_reads_its_own_variables() {
    // `y-macro-nested-read`: the read of the name is the local of the
    // helper, and the rule of the macro does not reach the body of a
    // function that the macro calls.
    let source = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " return mid(\"M\")\n",
        "}\n",
        "macro mid(p) {\n",
        " return p \"|\" helper()\n",
        "}\n",
        "helper() {\n",
        " local v\n",
        " v := \"h\"\n",
        " return v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    assert_eq!(the_answer(source), "M|h");
}
