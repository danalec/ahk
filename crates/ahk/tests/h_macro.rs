//! The `macro` keyword of the v2-H: a definition behind the `macro ` prefix,
//! whose body runs in the scope of the caller.
//!
//! The page `Macro.htm` of the fork says that the prefix is followed by a
//! space and not by a tab, that a macro "will use caller's scope for all
//! variables except for parameters", that "dynamic variable references will
//! also use caller's scope", and that "global and static variables are not
//! supported in macros".
//!
//! The row of the contract (`function`, `h2`) is a value of the tree now:
//! the name is the keyword of a definition and not a name a script calls,
//! and the reads of an expression answer what the release answers -- the
//! global of the name, and the empty text for a name the macro writes
//! (`h2_macro_reads.rs`, and the fourteen probes `x-macro-*`).
//!
//! **What is measured:** the release of the v2-H starts on this host, and the
//! nine cases of `scripts/contract-close-probes` were asked of it and of the
//! tree. Seven answer the same -- a macro reads the global of the caller,
//! reads a local of the caller, writes a local of the caller, takes a
//! parameter that shadows a static of the caller and a `&` parameter, and a
//! `global` inside a macro and a tab after the keyword are refused by both
//! (the texts of the two refusals are not the same ones). The two that
//! diverged are named in the cases that pin them: the `local` of a macro is
//! the variable of the caller, and the read of a variable inside an
//! expression is the global of the name -- both are carried now, and the
//! probes of `scripts/contract-close-probes/x-macro-*` measure the cases.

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

/// The output line of the report.
fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

/// Whether the script is refused: at the parse, or at the run.
fn is_refused(source: &str, dialect: &'static dyn Dialect) -> bool {
    match run(source, dialect) {
        None => true,
        Some(report) => !report.ok,
    }
}

#[test]
fn a_macro_reads_the_scope_of_the_caller_at_the_top_level() {
    let source = concat!(
        "g := \"global\"\n",
        "macro top(p) {\n return p \"|\" g\n}\n",
        "FileAppend(top(\"P\"), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "P|global");
}

#[test]
fn a_macro_reads_and_writes_the_local_of_the_caller() {
    // The body of the macro has no scope of its own: `v` is the local of the
    // function that called it, and the write of the macro is seen by it.
    //
    // **Measured on the release of the v2-H:** the write is seen by the caller
    // (`before!`), and the read that follows the write answers the empty text
    // -- `M||before!`, where the tree answered `M|before!|before!`. The
    // right-hand side of the assignment reads the `v` of the caller, and
    // every other read of the name answers the global of it, which the
    // script has not.
    let source = concat!(
        "caller() {\n",
        " local v\n",
        " v := \"before\"\n",
        " r := mid(\"M\")\n",
        " return r \"|\" v\n",
        "}\n",
        "macro mid(p) {\n",
        " v := v \"!\"\n",
        " return p \"|\" v\n",
        "}\n",
        "FileAppend(caller(), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "M||before!");
}

#[test]
fn a_parameter_shadows_a_static_of_the_frame_of_the_caller() {
    // The parameter is a local of the macro: it comes before the static of
    // the frame that runs.
    let source = concat!(
        "shadower() {\n",
        " static p := \"static-p\"\n",
        " return sh(\"arg\")\n",
        "}\n",
        "macro sh(p) {\n return p\n}\n",
        "FileAppend(shadower(), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "arg");
}

#[test]
fn a_reference_reads_the_variable_of_the_caller() {
    // A parameter written `&x` is an alias of the variable of the caller,
    // and the dynamic reference of the page is the one of the caller as well.
    let source = concat!(
        "dyn() {\n",
        " local d\n",
        " d := \"dyn\"\n",
        " return dynmacro(&d)\n",
        "}\n",
        "macro dynmacro(&x) {\n return x\n}\n",
        "FileAppend(dyn(), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "dyn");
}

#[test]
fn a_local_of_the_macro_is_the_variable_of_the_caller() {
    // **Measured on the release of the v2-H:** the `local` of the macro is the
    // variable of the caller there -- `macro-w|macro-w`, where the tree
    // answered `macro-w|caller-w` before this round. A macro has no scope of
    // its own: the parameters are the only names that are its own, and the
    // page speaks of the parameters alone.
    let source = concat!(
        "own() {\n",
        " local w\n",
        " w := \"caller-w\"\n",
        " r := withlocal()\n",
        " return r \"|\" w\n",
        "}\n",
        "macro withlocal() {\n",
        " local w\n",
        " w := \"macro-w\"\n",
        " return w\n",
        "}\n",
        "FileAppend(own(), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "macro-w|macro-w");
}

#[test]
fn global_and_static_are_refused_in_a_macro() {
    // The page: "Global and static variables are not supported in macros."
    for declaration in ["global g", "static s"] {
        let source = format!("macro bad(p) {{\n {declaration}\n return p\n}}\n");
        assert!(
            is_refused(&source, ahk::dialect::h2()),
            "a macro with `{declaration}` was accepted"
        );
    }
}

#[test]
fn a_tab_after_the_keyword_is_not_a_macro() {
    // The page says that the prefix is followed by a space, and not by a tab.
    let source = "macro\ttabbed(p) {\n return p\n}\n";
    assert!(
        is_refused(source, ahk::dialect::h2()),
        "a tab after the keyword made a macro"
    );
    // The same definition behind a space is a macro.
    let spaced = "macro tabbed(p) {\n return p\n}\nFileAppend(tabbed(\"T\"), \"*\")\n";
    let report = run(spaced, ahk::dialect::h2()).expect("the macro loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "T");
}

#[test]
fn the_plain_dialects_do_not_read_the_keyword() {
    // The keyword is the v2-H's alone: the v2 and the h1 refuse the line.
    let source = "macro f(p) {\n return p\n}\n";
    assert!(is_refused(source, ahk::dialect::v2()));
    assert!(is_refused(source, ahk::dialect::h1()));
}
