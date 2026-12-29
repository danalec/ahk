//! The three unsorted collections of the page `Object features` of the
//! AHK_H: `UMap`, `UArray` and `UObject`.
//!
//! The page says that "items and properties will be saved and enumerated in
//! the same order they were added", and that the unsorted order of an array
//! and of an object applies to their properties. The page documents the
//! three names inside another page, and the generator reads one name per
//! page, so it does not find them: `THE_NAMES_OF_A_PAGE` of
//! `scripts/measure-ahk-h.py` carries the three rows in a table of its own,
//! the way `THE_CLASSES` carries `JSON`, and `python
//! scripts/measure-ahk-h.py --check` is green with them.
//!
//! **What is not measured:** the release binary of the v2-H does not start on
//! the host of this round, so the semantics come from the CHM page. The
//! points the page leaves open are named in the cases that pin them.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the collections do not ask it.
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

#[test]
fn the_items_of_a_umap_keep_the_order_they_were_put_in() {
    // The page's example: `UMap("z", 1, "a", 2, 99, 3, 1, 4)` enumerates
    // the keys in the order they were put in, and not in the order of the v2
    // (which is 1, 99, "a", "z").
    let source = concat!(
        "m := UMap(\"z\", 1, \"a\", 2, 99, 3, 1, 4)\n",
        "for k, v in m {\n FileAppend(k \"=\" v, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("UMap loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "z=1");
    assert_eq!(line(&report, 1), "a=2");
    assert_eq!(line(&report, 2), "99=3");
    assert_eq!(line(&report, 3), "1=4");
}

#[test]
fn the_properties_of_the_three_keep_the_order_of_the_writes() {
    // The unsorted order applies to the properties of a map, of an array and
    // of an object; the items of an array are in the order of their places
    // already.
    let source = concat!(
        "m := UMap()\nm.p := 1\nm.b := 2\n",
        "for k, v in m.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
        "u := UArray()\nu.z := 1\nu.a := 2\n",
        "for k, v in u.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
        "o := UObject()\no.z := 1\no.a := 2\n",
        "for k, v in o.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the three load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "p");
    assert_eq!(line(&report, 1), "b");
    assert_eq!(line(&report, 2), "z");
    assert_eq!(line(&report, 3), "a");
    assert_eq!(line(&report, 4), "z");
    assert_eq!(line(&report, 5), "a");
}

#[test]
fn a_copy_keeps_the_order() {
    // Not measured against the fork: the copy of an unsorted collection is
    // unsorted as well. The flag of a map lives in its state, the one of an
    // array lives in the state of the array, and the one of an object is a
    // property of it: the three copies keep it.
    let source = concat!(
        "m := UMap(\"z\", 1, \"a\", 2)\nm.p := 1\nm.b := 2\ne := m.Clone()\n",
        "for k, v in e {\n FileAppend(k, \"*\")\n}\n",
        "for k, v in e.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
        "u := UArray()\nu.z := 1\nu.a := 2\nc := u.Clone()\n",
        "for k, v in c.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
        "o := UObject()\no.z := 1\no.a := 2\nd := o.Clone()\n",
        "for k, v in d.OwnProps() {\n FileAppend(k, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the three load");
    assert!(report.ok, "{:?}", report.error);
    let expected = ["z", "a", "p", "b", "z", "a", "z", "a"];
    for (index, answer) in expected.iter().enumerate() {
        assert_eq!(&line(&report, index), answer, "the line {index}");
    }
}

#[test]
fn a_write_over_a_property_keeps_its_place() {
    // Not measured against the fork: a write over a property that is there
    // is not an addition, so the property keeps the place of its first write.
    let source = concat!(
        "o := UObject()\no.z := 1\no.a := 2\no.z := 9\n",
        "for k, v in o.OwnProps() {\n FileAppend(k \"=\" v, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("UObject loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "z=9");
    assert_eq!(line(&report, 1), "a=2");
}

#[test]
fn the_compaction_of_a_map_keeps_the_order() {
    // The state of a map is compacted when most of its entries are taken
    // away: the entries that are left keep the order they were put in.
    let source = concat!(
        "big := UMap()\n",
        "Loop 100 {\n big[101 - A_Index] := A_Index\n}\n",
        "Loop 97 {\n big.Delete(A_Index)\n}\n",
        "for k, v in big {\n FileAppend(k, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("UMap loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "100");
    assert_eq!(line(&report, 1), "99");
    assert_eq!(line(&report, 2), "98");
}

#[test]
fn a_uobject_is_walked_by_for_in_the_order_of_the_writes() {
    // Measured on the binary of the v2-H (`for-object-v2.ahk`): the `for` of
    // a `UObject` gives its own properties in the order they were written --
    // `for k, v in o` the name and the value, `for k in o` the name alone --
    // and a `UObject` with no property has no turn. An instance of a class of
    // the script is not enumerable there, and the plain object of the v2 is
    // not one of the names of this page: the official v2.0.33 refuses the
    // `for` of an object, and so does the tree.
    let source = concat!(
        "o := UObject()\no.z := 1\no.a := 2\no.z := 9\n",
        "for k, v in o {\n FileAppend(k \"=\" v, \"*\")\n}\n",
        "for k in o {\n FileAppend(k, \"*\")\n}\n",
        "empty := UObject()\n",
        "for k, v in empty {\n FileAppend(\"never\", \"*\")\n}\n",
        "FileAppend(\"end\", \"*\")\n",
        "class C {\n m() {\n return 1\n }\n}\n",
        "i := C()\ni.z := 1\n",
        "try {\n for k, v in i {\n FileAppend(\"never\", \"*\")\n }\n",
        "} catch as e {\n FileAppend(e.Message, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("UObject loads");
    assert!(report.ok, "{:?}", report.error);
    let expected = ["z=9", "a=2", "z", "a", "end", "Value not enumerable."];
    for (index, answer) in expected.iter().enumerate() {
        assert_eq!(&line(&report, index), answer, "the line {index}");
    }
}

#[test]
fn the_plain_dialects_do_not_answer_the_names() {
    // The three rows are the v2-H's alone: the v2 and the h1 do not see them.
    for (dialect, name) in [
        (ahk::dialect::v2(), "the v2"),
        (ahk::dialect::h1(), "the h1"),
    ] {
        for source in ["m := UMap()\n", "u := UArray()\n", "o := UObject()\n"] {
            match run(source, dialect) {
                None => {}
                Some(report) => assert!(!report.ok, "{source} ran under {name}"),
            }
        }
    }
}

#[test]
fn h2_metadata_and_json_class_spelling() {
    let source = concat!(
        "jc := JSON.Prototype.__Class\n",
        "uv := UObject.IsVariadic\n",
        "ffm := FindFunc.MaxParams\n",
        "flm := FindLabel.MaxParams\n",
        "tcm := ToChar.MaxParams\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("h2 metadata loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("jc"), Some(&ahk::runtime::Value::Text("JSON".into())));
    assert_eq!(report.variables.get("uv"), Some(&ahk::runtime::Value::Int(1)));
    assert_eq!(report.variables.get("ffm"), Some(&ahk::runtime::Value::Int(2)));
    assert_eq!(report.variables.get("flm"), Some(&ahk::runtime::Value::Int(2)));
    assert_eq!(report.variables.get("tcm"), Some(&ahk::runtime::Value::Int(2)));
}
