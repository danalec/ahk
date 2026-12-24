//! The value of the condition of a hotkey: what `A_HotIf` holds, and what a
//! call of `HotIf` answers.
//!
//! Every expectation of this file was measured on the official binary of
//! v2.1-alpha.39 (`AutoHotkey64.exe --headless`, `/ErrorStdOut`) and, where
//! the v2.0.33 is named, on the official binary of v2.0.33. No hotkey is
//! registered by any script of this file: a condition is set with `HotIf`,
//! which registers nothing.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing.
#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {
    /// The hotkey is watched by the desktop of the test and not by the
    /// desktop of the machine.
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        Ok(format!("{name} is watched"))
    }
}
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

impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Native for Fake {
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        Ok(ahk::dll::NativeResult {
            kind: call.returns,
            value: ahk::dll::NativeValue::Integer(0),
        })
    }
}
impl Com for Fake {}

/// A script of one dialect, and the report of it.
fn run_with(source: &str, dialect: &'static dyn ahk::dialect::Dialect) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The output of a script of the v2.1 that ran.
fn the_output(source: &str) -> Vec<String> {
    let report = run_with(source, dialect::v2_1());
    assert!(report.ok, "{source}: {:?}", report.error);
    report.output
}

// ---------------------------------------------------------------------------
// The function of the condition.
// ---------------------------------------------------------------------------

/// `A_HotIf` holds the function of the condition and not the name of it.
///
/// Measured on the binary of v2.1-alpha.39: after `HotIf(F1)` the variable is
/// of the type `Func`, it answers the `Name`, the `MinParams` and the
/// `MaxParams` of the function, and a concatenation of it is the `TypeError`
/// "Expected a String but got a Func.".
#[test]
fn a_hotif_holds_the_function_of_the_condition() {
    let source = concat!(
        "F1(a) {\n    return 1\n}\n",
        "HotIf(F1)\n",
        "MsgBox Type(A_HotIf)\n",
        "MsgBox A_HotIf.Name\n",
        "MsgBox A_HotIf.MinParams \"|\" A_HotIf.MaxParams\n",
        "try {\n",
        "    x := A_HotIf . \"x\"\n",
        "    MsgBox \"no refusal\"\n",
        "} catch as e {\n",
        "    MsgBox e.__Class \"|\" e.Message\n",
        "}\n",
    );
    assert_eq!(
        the_output(source),
        vec![
            "Func",
            "F1",
            "1|1",
            "TypeError|Expected a String but got a Func.",
        ]
    );
}

/// `HotIf` answers the condition that was in force before the call, and the
/// answer is the function of it.
///
/// Measured on the binary of v2.1-alpha.39: `HotIf(F2)` answers the `Func` of
/// the condition that was in force, `HotIf()` answers the same `Func` and
/// leaves the variable holding the empty text.
#[test]
fn hotif_answers_the_condition_that_was_in_force_as_a_function() {
    let source = concat!(
        "F1(a) {\n    return 1\n}\n",
        "F2(a) {\n    return 2\n}\n",
        "HotIf(F1)\n",
        "previous := HotIf(F2)\n",
        "MsgBox Type(previous) \"|\" previous.Name\n",
        "MsgBox Type(A_HotIf) \"|\" A_HotIf.Name\n",
        "cleared := HotIf()\n",
        "MsgBox Type(cleared) \"|\" cleared.Name\n",
        "MsgBox Type(A_HotIf) \"|\" \"[\" A_HotIf \"]\"\n",
    );
    assert_eq!(
        the_output(source),
        vec!["Func|F1", "Func|F2", "Func|F2", "String|[]"]
    );
}

/// With no condition before the call, `HotIf` answers the empty text, and the
/// condition of the call is the function.
///
/// Measured on the binary of v2.1-alpha.39: the answer of a `HotIf` that had
/// no condition before it is a `String` that is empty, and the variable holds
/// the function of the call afterwards.
#[test]
fn hotif_answers_the_empty_text_when_there_was_no_condition() {
    let source = concat!(
        "F1(a) {\n    return 1\n}\n",
        "first := HotIf(F1)\n",
        "MsgBox Type(first) \"|\" \"[\" first \"]\"\n",
        "MsgBox Type(A_HotIf) \"|\" A_HotIf.Name\n",
    );
    assert_eq!(the_output(source), vec!["String|[]", "Func|F1"]);
}

/// A window condition takes the place of the function of the one before it:
/// the function of the condition that was in force is not carried over.
///
/// Measured on the binary of v2.1-alpha.39: a window condition is a function
/// of its own there, with no name and no parameter. The tree names a window
/// condition by the text of it, and this test pins that the function of the
/// condition before it is gone.
#[test]
fn a_window_condition_takes_the_place_of_the_function_of_the_one_before() {
    let source = concat!(
        "F1(a) {\n    return 1\n}\n",
        "HotIf(F1)\n",
        "MsgBox Type(A_HotIf)\n",
        "HotIfWinActive \"a window\"\n",
        "MsgBox Type(A_HotIf) \"|\" \"[\" A_HotIf \"]\"\n",
    );
    assert_eq!(
        the_output(source),
        vec!["Func", "String|[WinActive(\"a window\")]"]
    );
}

/// The function of the condition follows the condition into the hotkey that
/// took it.
///
/// The reference was not asked for this one: a hotkey of the reference is
/// registered with the desktop of the machine, and the probe of it would
/// watch a key there. The test pins that the object of the condition is the
/// value of `A_HotIf` after the hotkey took the condition, the way the text
/// of it was before.
#[test]
fn the_function_of_the_condition_follows_it_into_the_hotkey_that_took_it() {
    let source = concat!(
        "F1(a) {\n    return 1\n}\n",
        "F2(a) {\n    return 2\n}\n",
        "HotIf(F1)\n",
        "Hotkey(\"F1\", F2)\n",
        "MsgBox Type(A_HotIf) \"|\" A_HotIf.Name\n",
    );
    assert_eq!(the_output(source), vec!["Func|F1"]);
}

// ---------------------------------------------------------------------------
// The refusal of a parameter that is not a condition.
// ---------------------------------------------------------------------------

/// The refusal of a `HotIf` that is not a condition is of the class
/// `ValueError`.
///
/// Measured on the binaries of v2.1-alpha.39 and of v2.0.33: `HotIf(1)` and
/// `HotIf("F1")` are both the `ValueError` "Parameter #1 must match an
/// existing #HotIf expression.".
#[test]
fn the_refusal_of_a_hotif_that_is_not_a_condition_is_a_value_error() {
    let source = concat!(
        "try {\n",
        "    HotIf(1)\n",
        "    MsgBox \"no refusal\"\n",
        "} catch as e {\n",
        "    MsgBox e.__Class \"|\" e.Message\n",
        "}\n",
    );
    let expected = vec!["ValueError|Parameter #1 must match an existing #HotIf expression."];
    assert_eq!(the_output(source), expected);
    // The v2.0.33 answers the same class, and it has no `A_HotIf` at all.
    let report = run_with(source, dialect::v2());
    assert!(report.ok, "{source}: {:?}", report.error);
    assert_eq!(report.output, expected);
}
