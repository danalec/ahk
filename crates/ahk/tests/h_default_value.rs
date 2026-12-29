//! The default value of the objects of the AHK_H: the method `DefineDefault`
//! and the directive `#DefineDefaultObjectValue`.
//!
//! The page `Object features` of the fork says that the method answers for a
//! missing key or property instead of an error, that it answers the object,
//! and that the call with no argument restores the refusal. The directive
//! gives the objects of the script a value of their own; the page names one
//! directive for each of the three classes, and the contract carries the one
//! of the objects, so a map and an array answer only what their own
//! `DefineDefault` gave them.
//!
//! **What is not measured:** the release binary of the v2-H does not start on
//! the host of this round, so the semantics come from the CHM page. The
//! points the page leaves open are named in the cases that pin them: the
//! order of the value beside the `Default` property of the v2, and the place
//! of an array that is there and has no value of its own.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the mechanism of the objects does not ask it.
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
fn the_default_answers_a_property_and_an_item_of_the_three_classes() {
    // The page names an object, a map and an array. The value that is there
    // is not replaced: only the property and the item that are not there
    // take the default.
    let source = concat!(
        "o := Object()\no.DefineDefault(\"dflt\")\n",
        "m := Map(\"a\", 1)\nm.DefineDefault(0)\n",
        "a := [1, 2]\na.DefineDefault(\"da\")\n",
        "FileAppend(o.missing \"|\" o[\"missing\"], \"*\")\n",
        "FileAppend(m.zz \"|\" m[\"zz\"], \"*\")\n",
        "FileAppend(a.zz \"|\" a[9], \"*\")\n",
        "FileAppend(m[\"a\"] \"|\" a[1], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "dflt|dflt");
    assert_eq!(line(&report, 1), "0|0");
    assert_eq!(line(&report, 2), "da|da");
    assert_eq!(line(&report, 3), "1|1");
}

#[test]
fn the_call_with_no_argument_restores_the_refusal() {
    // The page says that the call with no argument takes the default away.
    let source = concat!(
        "m := Map()\n",
        "m.DefineDefault(0)\n",
        "m.DefineDefault()\n",
        "x := m[\"zz\"]\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(!report.ok, "the refusal came back");
    assert!(
        the_error(&report).contains("Item has no value."),
        "{}",
        the_error(&report)
    );
}

#[test]
fn the_value_is_kept_out_of_the_enumeration() {
    // The value is not a property of the object: `OwnProps` does not show
    // it, and the count of the own properties is the one of the script.
    let source = concat!(
        "o := Object()\no.DefineDefault(\"dflt\")\n",
        "m := Map(\"a\", 1)\nm.DefineDefault(0)\n",
        "a := [1, 2]\na.DefineDefault(\"da\")\n",
        "n := 0\nfor (name, value in o.OwnProps()) {\n n += 1\n}\n",
        "FileAppend(n, \"*\")\n",
        "n := 0\nfor (name, value in m.OwnProps()) {\n n += 1\n}\n",
        "FileAppend(n, \"*\")\n",
        "n := 0\nfor (name, value in a.OwnProps()) {\n n += 1\n}\n",
        "FileAppend(n, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(line(&report, 1), "0");
    assert_eq!(line(&report, 2), "0");
}

#[test]
fn a_key_that_is_not_a_place_is_still_a_failure() {
    // The mechanism takes the place of the error of an item that is not
    // there, and not of an error of the key: the index of an array is a
    // number, and a text is not one. This is the negative control of the
    // item path.
    let source = concat!(
        "a := [1, 2]\n",
        "a.DefineDefault(\"da\")\n",
        "x := a[\"x\"]\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(!report.ok, "the failure of the key stayed");
    assert!(
        the_error(&report).contains("Invalid index."),
        "{}",
        the_error(&report)
    );
}

#[test]
fn the_directive_answers_for_the_objects_of_the_script_alone() {
    // The page names `#DefineDefaultObjectValue`, `…ArrayValue` and
    // `…MapValue`; the contract carries the first one, and this tree answers
    // it for an object alone. A map and an array keep the refusal.
    let source = concat!(
        "#DefineDefaultObjectValue script-wide\n",
        "o := Object()\n",
        "FileAppend(o.x \"|\" o[\"x\"], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directive loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "script-wide|script-wide");

    let map = run(
        concat!("#DefineDefaultObjectValue script-wide\n", "x := Map()[\"zz\"]\n"),
        ahk::dialect::h2(),
    )
    .expect("the directive loads");
    assert!(!map.ok, "a map does not take the value of the objects");
    assert!(
        the_error(&map).contains("Item has no value."),
        "{}",
        the_error(&map)
    );

    let array = run(
        concat!("#DefineDefaultObjectValue script-wide\n", "x := [1][9]\n"),
        ahk::dialect::h2(),
    )
    .expect("the directive loads");
    assert!(!array.ok, "an array does not take the value of the objects");
    assert!(
        the_error(&array).contains("Invalid index."),
        "{}",
        the_error(&array)
    );
}

#[test]
fn each_directive_answers_for_its_own_class() {
    // The page names one directive for each of the three classes, and each
    // one answers for its own class.
    let source = concat!(
        "#DefineDefaultObjectValue obj-wide\n",
        "#DefineDefaultArrayValue arr-wide\n",
        "#DefineDefaultMapValue map-wide\n",
        "o := Object()\na := [1]\nm := Map(\"k\", 1)\n",
        "FileAppend(o.x \"|\" a[9] \"|\" m[\"zz\"], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directives load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "obj-wide|arr-wide|map-wide");
    // The two names that the contract does not carry are not directives of
    // the plain v2: the line holds no action.
    for directive in [
        "#DefineDefaultArrayValue x",
        "#DefineDefaultMapValue x",
    ] {
        match run(&format!("{directive}\nx := 1\n"), ahk::dialect::v2()) {
            None => {}
            Some(report) => assert!(!report.ok, "{directive} ran under the v2"),
        }
    }
}

#[test]
fn the_directive_without_a_value_answers_the_empty_text() {
    // The page of the directive says that the form without a value answers
    // the empty text.
    let source = concat!(
        "#DefineDefaultObjectValue\n",
        "#DefineDefaultArrayValue\n",
        "#DefineDefaultMapValue\n",
        "o := Object()\na := [1]\nm := Map()\n",
        "FileAppend(\"[\" o.x \"|\" a[9] \"|\" m[\"zz\"] \"]\", \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the directives load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "[||]");
}

#[test]
fn the_default_property_of_the_v2_comes_first() {
    // Not measured against the fork: the tree keeps the order it has for the
    // `Default` property of the v2 -- the property the script wrote wins over
    // the value of the fork -- and this case pins that choice.
    let source = concat!(
        "m := Map()\n",
        "m.Default := \"prop\"\n",
        "m.DefineDefault(\"fork\")\n",
        "FileAppend(m[\"zz\"], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "prop");
}

#[test]
fn a_place_without_a_value_takes_the_default() {
    // Not measured against the fork: the place of an array that is there and
    // has no value of its own is answered the way the `Default` property of
    // the v2 answers it.
    let source = concat!(
        "h := [1, , 3]\n",
        "h.DefineDefault(\"dh\")\n",
        "FileAppend(h[2], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the mechanism loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "dh");
}

#[test]
fn the_plain_dialects_do_not_answer_the_mechanism() {
    // The v2.0.33 does not see the method, and the two gates that do not
    // carry it say so themselves.
    assert!(ahk::dialect::h2().carries_the_default_of_an_object());
    assert!(!ahk::dialect::v2().carries_the_default_of_an_object());
    assert!(!ahk::dialect::h1().carries_the_default_of_an_object());
    let report = run(
        "o := Object()\no.DefineDefault(\"dflt\")\n",
        ahk::dialect::v2(),
    )
    .expect("the script of the v2 loads");
    assert!(!report.ok, "the v2 does not carry the method");
    assert!(
        the_error(&report).contains("DefineDefault"),
        "{}",
        the_error(&report)
    );
}
