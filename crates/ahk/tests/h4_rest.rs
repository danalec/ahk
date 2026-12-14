//! The refusals of the phase H4 that the tree carried last, against a
//! machine of the test.
//!
//! Two readings of the binaries of the fork are pinned here:
//!
//! * **The target that the fork does not find is refused when the object is
//!   made**, and not at the first call: the fork binds the function while it
//!   makes the object. Under the h1 the call answers the empty text and
//!   writes `-4` in `ErrorLevel` outside a `try`, and throws `-4` inside one
//!   -- with `DynaCall` for the `What` and an empty `Extra`. Under the h2
//!   the refusal is thrown at the creation, inside a `try` and outside one,
//!   with `Call to nonexistent function.` for its `Message`, `DynaCall` for
//!   its `What` and an empty `Extra`.
//! * **An array with no item is the refusal of the array**, and not of the
//!   definition: the fork asks the array for its first item and there is
//!   none. Under the h1 it is the stage 2 (`-2`, `DynaCall`, an empty
//!   `Extra`), and under the h2 it is `Invalid index.` with
//!   `Array.Prototype.__Item.Get` for its `What` and `1` for its `Extra`.
//!
//! Measured on the two binaries of the fork (the v1-H 1.1.37.02 and the
//! v2-H 2.0-beta.1) with `--headless /ErrorStdOut`, one process per probe.
//! A target that names a library is asked of the desktop when the object is
//! made, the way the fork asks the machine: a machine that answers the
//! question refuses the object, and a desktop that cannot answer keeps the
//! failure of the first call. A bare name that is not a number keeps that
//! failure as well.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::time::Duration;

/// The desktop of the tests: a machine of the test that answers nothing,
/// so that a call that is made is seen.
#[derive(Debug, Default)]
struct Fake {
    /// The calls the script made, the way the machine saw them.
    calls: Vec<String>,
    /// The questions the script put to the machine about the function of a
    /// library, the way the machine saw them.
    questions: Vec<String>,
    /// The functions of the modules that are in the process, by the name of
    /// the library.
    ///
    /// A machine that holds none refuses the question, and the tree keeps
    /// the answer of the first call: that is the desktop of every test that
    /// does not ask for a module.
    modules: Option<BTreeMap<String, Vec<String>>>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Fake {}
impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        self.calls
            .push(format!("{}\\{}", call.library, call.function));
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
        })
    }

    fn the_function_of_a_library_is_found(
        &mut self,
        library: &str,
        function: &str,
    ) -> Result<bool, String> {
        self.questions.push(format!("{library}\\{function}"));
        let Some(modules) = &self.modules else {
            return Err("the machine of the test holds no module".to_string());
        };
        Ok(modules
            .get(library)
            .is_some_and(|names| names.iter().any(|name| name == function)))
    }
}
impl Network for Fake {}
impl Pictures for Fake {}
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
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// Run a script of a gate against a desktop, and answer the report.
fn run_in(desktop: &mut Fake, source: &str, dialect: &'static dyn Dialect) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// Run a script of a gate against the machine of the test, and answer the
/// report and the calls the machine saw.
fn run(source: &str, dialect: &'static dyn Dialect) -> (Report, Vec<String>) {
    let mut fake = Fake::default();
    let report = run_in(&mut fake, source, dialect);
    (report, fake.calls)
}

/// The script of the v1 that catches the refusal of a call of `DynaCall`
/// and writes the `What`, the `Message` and the `Extra` of the exception.
fn the_caught_refusal_of_the_v1(call: &str) -> String {
    format!(
        concat!(
            "out := \"\"\n",
            "try\n{{\n{0}\nout := \"made\"\n}}\n",
            "catch e\n{{\nout := e.What . \"|\" . e.Message . \"|\" . e.Extra\n}}\n",
            "FileAppend, %out%, *\n"
        ),
        call
    )
}

/// The script of the v2 that catches the refusal of a call of `DynaCall`
/// and writes the `What`, the `Message` and the `Extra` of the exception.
fn the_caught_refusal_of_the_v2(call: &str) -> String {
    format!(
        concat!(
            "out := \"\"\n",
            "try {{\n{0}\nout := \"made\"\n}} catch as e {{\n",
            "out := e.What \"|\" e.Message \"|\" e.Extra\n}}\n",
            "FileAppend(out, \"*\")\n"
        ),
        call
    )
}

/// The script of the v1 that makes the call outside a `try` and writes the
/// `ErrorLevel` it left and the text of the answer.
fn the_refusal_outside_a_try_of_the_v1(call: &str) -> String {
    format!(
        concat!("{0}\nlv := ErrorLevel\ntx := f . \"\"\nFileAppend, %lv%|%tx%, *\n"),
        call
    )
}

/// The target that the fork does not find is refused when the object is
/// made.
///
/// Measured on the binary of the v1-H: `DynaCall(0, "i")` inside a `try`
/// throws `-4` with `DynaCall` for its `What` and an empty `Extra`, and
/// outside a `try` it answers the empty text and writes `-4` in
/// `ErrorLevel`. Measured on the binary of the v2-H: the same call throws
/// `Call to nonexistent function.` with `DynaCall` for its `What` and an
/// empty `Extra`, and a bare name of digits (`"12345"`) and a bare name
/// that is an address (`"0x1000"`) are refused the same way.
#[test]
fn the_target_that_is_not_found_is_refused_when_the_object_is_made() {
    let (report, calls) = run(
        &the_caught_refusal_of_the_v1("f := DynaCall(0, \"i\")"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(calls.is_empty(), "h1 asked the machine: {calls:?}");
    assert_eq!(report.output.join(""), "DynaCall|-4|", "h1 threw");

    let (report, calls) = run(
        &the_refusal_outside_a_try_of_the_v1("f := DynaCall(0, \"i\")"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(calls.is_empty(), "h1 asked the machine: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "-4|",
        "h1 answered the empty text and wrote -4 in ErrorLevel"
    );

    for target in ["0", "\"12345\"", "\"0x1000\""] {
        let (report, calls) = run(
            &the_caught_refusal_of_the_v2(&format!("f := DynaCall({target}, \"i\")")),
            ahk::dialect::h2(),
        );
        assert!(report.ok, "h2 {target}: {:?}", report.error);
        assert!(calls.is_empty(), "h2 {target} asked the machine: {calls:?}");
        assert_eq!(
            report.output.join(""),
            "DynaCall|Call to nonexistent function.|",
            "h2 refused the target {target}"
        );
    }
}

/// An integer that is an address makes an object, and a desktop that cannot
/// answer the question of the library keeps the object.
///
/// Measured on both binaries: `DynaCall(1, "i")`, `DynaCall(65535, "i")`,
/// `DynaCall(65536, "i")` and `DynaCall(-1, "i")` make an object, and so
/// does a target that names a library. The machine of this test holds no
/// module, so it refuses the question of the library and the tree keeps the
/// answer of the first call: `kernel32\Sleep` is an object here.
#[test]
fn an_integer_that_is_an_address_makes_an_object() {
    for target in ["1", "65535", "65536", "-1", "\"kernel32\\Sleep\""] {
        let (report, calls) = run(
            &the_caught_refusal_of_the_v1(&format!("f := DynaCall({target}, \"i\")")),
            ahk::dialect::h1(),
        );
        assert!(report.ok, "h1 {target}: {:?}", report.error);
        assert!(calls.is_empty(), "h1 {target} asked the machine: {calls:?}");
        assert_eq!(
            report.output.join(""),
            "made",
            "h1 made an object for the target {target}"
        );

        let (report, calls) = run(
            &the_caught_refusal_of_the_v2(&format!("f := DynaCall({target}, \"i\")")),
            ahk::dialect::h2(),
        );
        assert!(report.ok, "h2 {target}: {:?}", report.error);
        assert!(calls.is_empty(), "h2 {target} asked the machine: {calls:?}");
        assert_eq!(
            report.output.join(""),
            "made",
            "h2 made an object for the target {target}"
        );
    }
}

/// An array with no item is the refusal of the array, and not of the
/// definition.
///
/// Measured on the binary of the v1-H: `DynaCall("kernel32\Sleep", [])`
/// inside a `try` throws `-2` with `DynaCall` for its `What` and an empty
/// `Extra`. Measured on the binary of the v2-H: the same call throws
/// `Invalid index.` with `Array.Prototype.__Item.Get` for its `What` and
/// `1` for its `Extra`.
///
/// The v2-H also makes the object before it raises the error, and it raises
/// it after the statement; the tree refuses the object instead, and says so
/// in the report of this phase.
#[test]
fn an_array_with_no_item_is_the_refusal_of_the_array() {
    let (report, calls) = run(
        &the_caught_refusal_of_the_v1("f := DynaCall(\"kernel32\\Sleep\", [])"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(calls.is_empty(), "h1 asked the machine: {calls:?}");
    assert_eq!(report.output.join(""), "DynaCall|-2|", "h1 threw");

    let (report, calls) = run(
        &the_refusal_outside_a_try_of_the_v1("f := DynaCall(\"kernel32\\Sleep\", [])"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(calls.is_empty(), "h1 asked the machine: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "-2|",
        "h1 answered the empty text and wrote -2 in ErrorLevel"
    );

    let (report, calls) = run(
        &the_caught_refusal_of_the_v2("f := DynaCall(\"kernel32\\Sleep\", [])"),
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert!(calls.is_empty(), "h2 asked the machine: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "Array.Prototype.__Item.Get|Invalid index.|1",
        "h2 threw"
    );
}

/// An array whose first item is a text is the definition, and an array
/// whose first item is not a text is the stage 2 of the fork.
///
/// Measured on both binaries: `["i"]` makes an object, and `[1]` is
/// `Invalid arg type.` with `DynaCall` for both the `What` and the `Extra`
/// under the h2, and `-2` under the h1.
#[test]
fn an_array_whose_first_item_is_a_text_is_the_definition() {
    let (report, calls) = run(
        &the_caught_refusal_of_the_v1("f := DynaCall(\"kernel32\\Sleep\", [\"i\"])"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(calls.is_empty(), "h1 asked the machine: {calls:?}");
    assert_eq!(report.output.join(""), "made", "h1 made an object");

    let (report, calls) = run(
        &the_caught_refusal_of_the_v2("f := DynaCall(\"kernel32\\Sleep\", [\"i\"])"),
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert!(calls.is_empty(), "h2 asked the machine: {calls:?}");
    assert_eq!(report.output.join(""), "made", "h2 made an object");

    let (report, calls) = run(
        &the_caught_refusal_of_the_v2("f := DynaCall(\"kernel32\\Sleep\", [1])"),
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert!(calls.is_empty(), "h2 asked the machine: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "DynaCall|Invalid arg type.|DynaCall",
        "h2 refused the array whose first item is a number"
    );
}

/// The machine of the test that holds the modules of a process: `kernel32`
/// is in the process and carries `MulDiv` and `Sleep`, and no other library
/// is there.
fn the_desktop_with_modules() -> Fake {
    Fake {
        modules: Some(BTreeMap::from([(
            "kernel32".to_string(),
            vec!["MulDiv".to_string(), "Sleep".to_string()],
        )])),
        ..Fake::default()
    }
}

/// A target that names a library the machine does not carry is refused when
/// the object is made.
///
/// Measured on both binaries of the fork: `DynaCall("nosuchlib\NoSuchFunction",
/// "i")` and `DynaCall("kernel32\NoSuchFunction", "i")` are refused at the
/// creation -- the line that would say the object was made never runs. Under
/// the h1 the refusal is `-4` with `DynaCall` for its `What` inside a `try`,
/// and the empty text with `-4` in `ErrorLevel` outside one; under the h2 it
/// is `Call to nonexistent function.` with `DynaCall` for its `What`.
///
/// The fork looks the function up among the modules that are **in the
/// process**: it does not load the library when it makes the object, so a
/// library that is on disk and not in the process is refused as well.
#[test]
fn a_target_that_names_a_library_the_machine_does_not_carry_is_refused_when_the_object_is_made() {
    for target in ["nosuchlib\\NoSuchFunction", "kernel32\\NoSuchFunction"] {
        let call = format!("f := DynaCall(\"{target}\", \"i\")");

        let mut desktop = the_desktop_with_modules();
        let report = run_in(&mut desktop, &the_caught_refusal_of_the_v1(&call), ahk::dialect::h1());
        assert!(report.ok, "h1 {target}: {:?}", report.error);
        assert!(
            desktop.calls.is_empty(),
            "h1 {target} asked the machine: {:?}",
            desktop.calls
        );
        assert_eq!(
            desktop.questions,
            vec![target.to_string()],
            "h1 {target} asked the desktop"
        );
        assert_eq!(
            report.output.join(""),
            "DynaCall|-4|",
            "h1 refused the target {target}"
        );

        let mut desktop = the_desktop_with_modules();
        let report = run_in(
            &mut desktop,
            &the_refusal_outside_a_try_of_the_v1(&call),
            ahk::dialect::h1(),
        );
        assert!(report.ok, "h1 {target} outside a try: {:?}", report.error);
        assert!(
            desktop.calls.is_empty(),
            "h1 {target} outside a try asked the machine: {:?}",
            desktop.calls
        );
        assert_eq!(
            report.output.join(""),
            "-4|",
            "h1 answered the empty text and wrote -4 in ErrorLevel for {target}"
        );

        let mut desktop = the_desktop_with_modules();
        let report = run_in(&mut desktop, &the_caught_refusal_of_the_v2(&call), ahk::dialect::h2());
        assert!(report.ok, "h2 {target}: {:?}", report.error);
        assert!(
            desktop.calls.is_empty(),
            "h2 {target} asked the machine: {:?}",
            desktop.calls
        );
        assert_eq!(
            desktop.questions,
            vec![target.to_string()],
            "h2 {target} asked the desktop"
        );
        assert_eq!(
            report.output.join(""),
            "DynaCall|Call to nonexistent function.|",
            "h2 refused the target {target}"
        );
    }
}

/// A target whose function the machine carries makes an object, and a
/// desktop that cannot answer the question of the library keeps the answer
/// of the first call.
///
/// Measured on both binaries of the fork: `DynaCall("kernel32\MulDiv", "iii")`
/// makes an object. The machine of the first test carries `MulDiv`, and the
/// call of the object goes to the machine. The machine of the second test
/// holds no module and refuses the question: the object is made all the same
/// and the call goes to the machine, which is the answer of the first call
/// that the tree kept before it could ask.
#[test]
fn a_target_whose_function_the_machine_carries_makes_an_object() {
    let mut desktop = the_desktop_with_modules();
    let report = run_in(
        &mut desktop,
        &the_caught_refusal_of_the_v1("f := DynaCall(\"kernel32\\MulDiv\", \"iii\")"),
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert!(desktop.calls.is_empty(), "h1 asked the machine: {:?}", desktop.calls);
    assert_eq!(
        desktop.questions,
        vec!["kernel32\\MulDiv".to_string()],
        "h1 asked the desktop"
    );
    assert_eq!(report.output.join(""), "made", "h1 made an object");

    let mut desktop = the_desktop_with_modules();
    let report = run_in(
        &mut desktop,
        &the_caught_refusal_of_the_v2("f := DynaCall(\"kernel32\\MulDiv\", \"iii\")"),
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert!(desktop.calls.is_empty(), "h2 asked the machine: {:?}", desktop.calls);
    assert_eq!(
        desktop.questions,
        vec!["kernel32\\MulDiv".to_string()],
        "h2 asked the desktop"
    );
    assert_eq!(report.output.join(""), "made", "h2 made an object");

    // The desktop that refuses the question: the object is made, and the
    // call of the object goes to the machine.
    for (dialect, script) in [
        (
            ahk::dialect::h1(),
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "x := f.(6, 7, 2)\n",
                "FileAppend, %x%, *\n"
            ),
        ),
        (
            ahk::dialect::h2(),
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "x := f(6, 7, 2)\n",
                "FileAppend(x, \"*\")\n"
            ),
        ),
    ] {
        let mut desktop = Fake::default();
        let report = run_in(&mut desktop, script, dialect);
        assert!(report.ok, "the desktop that refuses: {:?}", report.error);
        assert_eq!(
            desktop.questions,
            vec!["kernel32\\MulDiv".to_string()],
            "the tree asked the desktop"
        );
        assert_eq!(
            desktop.calls,
            vec!["kernel32\\MulDiv".to_string()],
            "the call of the object went to the machine"
        );
        assert_eq!(report.output.join(""), "0", "the machine of the test answered");
    }
}
