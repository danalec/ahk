//! The two mechanisms of the page `Object features` of the AHK_H that are
//! not the default value: the `#MapCaseSense` of the maps that follow, and
//! the `Map(obj)` that one object initializes.
//!
//! Neither name is a row of the contract -- the page documents them inside
//! another page, and the generator reads one name per page -- and the surface
//! does not show them, the way it does not show the HWND form of
//! `OnMessage`. The three collections of the same page (`UMap`, `UArray` and
//! `UObject`) are rows: the generator carries them in a table of its own.
//!
//! **What is not measured:** the release binary of the v2-H does not start on
//! the host of this round, so the semantics come from the CHM page. The
//! points the page leaves open are named in the cases that pin them.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the mechanisms of the maps do not ask it.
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

/// The text of the failure of a report that did not finish.
fn the_error(report: &Report) -> String {
    report.error.clone().unwrap_or_default()
}

#[test]
fn the_directive_sets_the_case_of_the_maps_that_follow() {
    // The page: with `#MapCaseSense Off`, `obj["A"] := 1` and
    // `obj["a"] := 2` leave one entry, and `obj["A"]` shows 2.
    let source = concat!(
        "#MapCaseSense Off\n",
        "m := Map()\n",
        "m[\"A\"] := 1\n",
        "m[\"a\"] := 2\n",
        "FileAppend(m[\"A\"] \"|\" m[\"a\"] \"|\" m.Count, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directive loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "2|2|1");
}

#[test]
fn the_property_of_a_map_wins_over_the_directive() {
    // The `CaseSense` of a map is the case of that map, whatever the
    // directive said for the maps that follow.
    let source = concat!(
        "#MapCaseSense Off\n",
        "n := Map()\n",
        "n.CaseSense := \"On\"\n",
        "n[\"A\"] := 1\n",
        "n[\"a\"] := 2\n",
        "FileAppend(n[\"A\"] \"|\" n[\"a\"] \"|\" n.Count, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directive loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1|2|2");
}

#[test]
fn a_value_that_is_not_one_of_the_three_is_refused() {
    // Not measured against the fork: the tree refuses the value the way the
    // `CaseSense` property refuses a value it does not know.
    let report = run("#MapCaseSense Maybe\nm := Map()\n", ahk::dialect::h2())
        .expect("the directive loads");
    assert!(!report.ok, "the value is refused");
    assert!(
        the_error(&report).contains("Parameter #1 invalid."),
        "{}",
        the_error(&report)
    );
    // The name is not a directive of the plain v2: the line holds no action.
    match run("#MapCaseSense Off\nm := Map()\n", ahk::dialect::v2()) {
        None => {}
        Some(report) => assert!(!report.ok, "#MapCaseSense ran under the v2"),
    }
}

#[test]
fn the_directive_reaches_the_maps_that_follow_it_only() {
    // Measured on the tree: the directive is read where it stands, so a map
    // that the script made before the line keeps the case that matters, and
    // the maps made after it take the directive. **Not measured against the
    // fork**: whether it reads the directive at the load, and whether it
    // reaches a map that a function makes after the line.
    let source = concat!(
        "m := Map()\n",
        "m[\"A\"] := 1\n",
        "m[\"a\"] := 2\n",
        "#MapCaseSense Off\n",
        "n := Map()\n",
        "n[\"B\"] := 1\n",
        "n[\"b\"] := 2\n",
        "FileAppend(m.Count \"|\" n.Count, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directive loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "2|1");
}

#[test]
fn a_map_is_made_from_an_object_only() {
    // Measured on the binary of the v2-H: `Map()` takes one object and uses
    // it for the initialization -- `Map({z: 1, a: 2})` is a map of two entries
    // -- and refuses a map, an array and a text with "Invalid number of
    // parameters.". The page says that the object can be an object, a map or
    // an array; the binary takes the object alone.
    let source = concat!(
        "o := Map({z: 1, a: 2})\n",
        "FileAppend(o.Count \"|\" o[\"z\"] \"|\" o[\"a\"], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the call loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "2|1|2");
    for source in [
        "m := Map(Map(\"x\", 1))\n",
        "m := Map([10, 20])\n",
        "m := Map(\"a\")\n",
    ] {
        let report = run(source, ahk::dialect::h2()).expect("the call loads");
        assert!(!report.ok, "{source} was accepted");
        assert!(
            the_error(&report).contains("Invalid number of parameters."),
            "{}",
            the_error(&report)
        );
    }
}

#[test]
fn the_plain_v2_does_not_take_one_object() {
    // The v2 refuses a call of `Map` with one argument.
    let report = run("m := Map({z: 1})\n", ahk::dialect::v2()).expect("the call loads");
    assert!(!report.ok, "the object was accepted");
    assert!(
        the_error(&report).contains("Invalid number of parameters."),
        "{}",
        the_error(&report)
    );
}

#[test]
fn the_keys_of_an_object_are_the_names_of_its_properties() {
    // Not measured against the fork: the key of a pair is the name of the
    // property, so a property whose name is a number is a text key.
    let source = concat!(
        "m := Map({z: 1, 99: 3})\n",
        "FileAppend(m[\"99\"] \"|\" m.Has(99) \"|\" m.Has(\"99\"), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the call loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "3|0|1");
}
