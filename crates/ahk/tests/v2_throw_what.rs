//! The `What` of an error of the v2 and of the v2.1 that the call does not
//! give one.
//!
//! Every case here was measured on the official binaries of AutoHotkey
//! v2.0.33 and of v2.1-alpha.39 and on the binary of the v2-H of the fork,
//! all three run through the launcher that keeps the probe on a desktop of
//! its own. The three answer the same: the name is the one of the place the
//! object is **made** in -- the innermost function or method, the way v2
//! spells the name of a member of a class, and the empty text at the top
//! level of the script and in a function that has no name -- and the `throw`
//! does not change it. When a binary and the tree disagree, the binary is
//! the authority.
//!
//! Two shapes of the name of a member of a class are **not** pinned here,
//! because the tree spells the frame of the call differently and that is a
//! defect of the frame and not of the `What`: the static method (the
//! binaries answer `C.S`, the tree `C.Prototype.S`) and the getter of a
//! property (the binaries answer `C.Prototype.p.get`, the tree
//! `C.Prototype.p`). A class of the script that extends `Error` is not
//! pinned either: the binaries give it the properties of an error, and the
//! tree gives it none.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that does nothing.
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Files for Fake {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok("C:\\work".to_string())
    }
}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}

impl Processes for Fake {
    fn run(&mut self, _program: &str, _arguments: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}

impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _name: &str) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no screen".into())
    }
}

impl Dialogs for Fake {
    fn msg_box_with_the_timeout(
        &mut self,
        _text: &str,
        _title: &str,
        _options: i64,
        _timeout: Option<f64>,
    ) -> Result<String, String> {
        Ok("OK".to_string())
    }
}

/// Run a script of a dialect of the v2, and answer with the report.
fn run_in(dialect: &'static dyn ahk::dialect::Dialect, script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect).expect("the script of the v2 parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect)
        .run(&statements)
}

/// The `What` that the script writes, in brackets, under the v2 and the v2.1.
fn the_what(script: &str) -> String {
    let mut answers = Vec::new();
    for dialect in [dialect::v2(), dialect::v2_1()] {
        let report = run_in(dialect, script);
        assert!(report.ok, "{script}: {:?}", report.error);
        answers.push(report.output.concat());
    }
    assert_eq!(answers[0], answers[1], "the v2 and the v2.1 disagree: {script}");
    answers.remove(0)
}

/// The `catch` that writes the `What` of the value it took.
const THE_CATCH: &str = "catch any as e\n{\nMsgBox \"[\" e.What \"]\"\n}\n";

/// The `catch` that writes the class of the failure of a read of the `What`.
const THE_CATCH_OF_A_READ: &str = "catch any as e\n{\ntry\n{\nMsgBox \"[\" e.What \"]\"\n}\ncatch any as err\n{\nMsgBox \"refused: \" err.__Class\n}\n}\n";

/// The `What` of an error whose call gives none is the name of the thing
/// that runs where the object is made.
///
/// Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of the v2-H: the
/// `What` is the name of the innermost function or method -- the name of a
/// method of the v2 carries the `Prototype` of the class, "C.Prototype.M",
/// and it is the name of the class the method is defined in --, and the
/// empty text at the top level of the script and in a function that has no
/// name. The name is the one of the place the object is made in: an object
/// that is made in a function and thrown at the top level keeps the name of
/// the function, and one that is made at the top level and thrown in a
/// function keeps none. An object that is never thrown carries the name
/// already.
#[test]
fn the_what_of_an_error_that_is_made_is_the_name_of_the_place_it_is_made_in() {
    for (script, answer) in [
        // The top level of the script.
        (
            format!("try\n{{\nthrow Error(\"m\")\n}}\n{THE_CATCH}"),
            "[]",
        ),
        // A function.
        (
            format!("f()\n{{\nthrow Error(\"m\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"),
            "[f]",
        ),
        // The innermost function of a chain.
        (
            format!(
                "inner()\n{{\nthrow Error(\"m\")\n}}\nouter()\n{{\ninner()\n}}\ntry\n{{\nouter()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // Made in the innermost function, thrown by the caller.
        (
            format!(
                "inner()\n{{\nreturn Error(\"m\")\n}}\nouter()\n{{\ne := inner()\nthrow e\n}}\ntry\n{{\nouter()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // Made in a function, thrown at the top level.
        (
            format!("make()\n{{\nreturn Error(\"m\")\n}}\ntry\n{{\nthrow make()\n}}\n{THE_CATCH}"),
            "[make]",
        ),
        // Made at the top level, thrown in a function.
        (
            format!(
                "top := Error(\"m\")\nthrower()\n{{\nglobal top\nthrow top\n}}\ntry\n{{\nthrower()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // An object that is never thrown.
        (
            "f()\n{\nreturn Error(\"m\")\n}\ne := f()\nMsgBox \"[\" e.What \"]\"\n".to_string(),
            "[f]",
        ),
        // An object of the top level that is never thrown.
        (
            "e := Error(\"m\")\nMsgBox \"[\" e.What \"]\"\n".to_string(),
            "[]",
        ),
        // Thrown in a function, caught, and thrown again at the top level.
        (
            "first()\n{\nthrow Error(\"m\")\n}\ntry\n{\ntry\n{\nfirst()\n}\ncatch any as e\n{\nthrow e\n}\n}\ncatch any as e2\n{\nMsgBox \"[\" e2.What \"]\"\n}\n"
                .to_string(),
            "[first]",
        ),
        // The name is the one the script wrote.
        (
            format!("MyFunc()\n{{\nthrow Error(\"m\")\n}}\ntry\n{{\nMyFunc()\n}}\n{THE_CATCH}"),
            "[MyFunc]",
        ),
        // The call through a variable that holds the name.
        (
            format!(
                "inner()\n{{\nthrow Error(\"m\")\n}}\ntry\n{{\nf := \"inner\"\n%f%()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // A method of a class.
        (
            format!(
                "class C\n{{\nM()\n{{\nthrow Error(\"m\")\n}}\n}}\ntry\n{{\no := C()\no.M()\n}}\n{THE_CATCH}"
            ),
            "[C.Prototype.M]",
        ),
        // The method of the class it is defined in, and not of the class of
        // the object.
        (
            format!(
                "class Base\n{{\nB()\n{{\nthrow Error(\"m\")\n}}\n}}\nclass Derived extends Base\n{{\n}}\ntry\n{{\no := Derived()\no.B()\n}}\n{THE_CATCH}"
            ),
            "[Base.Prototype.B]",
        ),
        // The constructor of a class.
        (
            format!(
                "class C\n{{\n__New()\n{{\nthrow Error(\"m\")\n}}\n}}\ntry\n{{\no := C()\n}}\n{THE_CATCH}"
            ),
            "[C.Prototype.__New]",
        ),
        // The `__Get` of a class.
        (
            format!(
                "class C\n{{\n__Get(name, params)\n{{\nthrow Error(\"m\")\n}}\n}}\ntry\n{{\no := C()\nv := o.Foo\n}}\n{THE_CATCH}"
            ),
            "[C.Prototype.__Get]",
        ),
        // A method that another method of the same class calls.
        (
            format!(
                "class C\n{{\nInner()\n{{\nthrow Error(\"m\")\n}}\nOuter()\n{{\nthis.Inner()\n}}\n}}\ntry\n{{\no := C()\no.Outer()\n}}\n{THE_CATCH}"
            ),
            "[C.Prototype.Inner]",
        ),
        // A function that a method calls.
        (
            format!(
                "f()\n{{\nthrow Error(\"m\")\n}}\nclass C\n{{\nM()\n{{\nf()\n}}\n}}\ntry\n{{\no := C()\no.M()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // Made in a function, thrown in a deeper function of another chain.
        (
            format!(
                "make()\n{{\nreturn Error(\"m\")\n}}\nthrower()\n{{\nthrow make()\n}}\ntry\n{{\nthrower()\n}}\n{THE_CATCH}"
            ),
            "[make]",
        ),
        // Made at the top level, thrown in a method.
        (
            format!(
                "top := Error(\"m\")\nclass C\n{{\nM()\n{{\nglobal top\nthrow top\n}}\n}}\ntry\n{{\no := C()\no.M()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // Made at the top level, inside a catch.
        (
            "try\n{\nthrow \"a text\"\n}\ncatch any as e\n{\ntry\n{\nthrow Error(\"m\")\n}\ncatch any as e2\n{\nMsgBox \"[\" e2.What \"]\"\n}\n}\n"
                .to_string(),
            "[]",
        ),
        // A class of the errors of the runtime.
        (
            format!(
                "f()\n{{\nthrow ValueError(\"m\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // A call with no argument at all.
        (
            format!("f()\n{{\nthrow Error()\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"),
            "[f]",
        ),
        // A function that has no name: the fat arrow of the top level.
        (
            format!("try\n{{\ng := () => Error(\"m\")\nthrow g()\n}}\n{THE_CATCH}"),
            "[]",
        ),
        // A function that has no name, inside a function that has one.
        (
            format!(
                "outer()\n{{\ng := () => Error(\"m\")\nthrow g()\n}}\ntry\n{{\nouter()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // A label that a `Goto` reaches: the v2 has no subroutine of a
        // label, and the name of the label is not the name of anything.
        (
            format!(
                "Goto Sub\n\nSub:\ntry\n{{\nthrow Error(\"m\")\n}}\n{THE_CATCH}ExitApp\n"
            ),
            "[]",
        ),
    ] {
        assert_eq!(the_what(&script), answer, "{script}");
    }
}

/// The `What` that the call gives is the `What` of the object, and a value
/// that is not an error is not named.
///
/// Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of the v2-H: the
/// `What` that the call gives is kept, even when it is the empty text; the
/// `What` that the call leaves out -- the parameter that is not there, or the
/// hole between two commas -- is the name of the place the object is made
/// in, whatever the arguments that come after it are; a `What` that the
/// script writes after the object was made is kept, and one that it writes
/// empty is not named again by the `throw`; and a value that is not an error
/// carries no name at all.
#[test]
fn the_what_that_the_call_gives_is_kept_and_a_value_that_is_not_an_error_is_not_named() {
    for (script, answer) in [
        // The `What` that the call gives.
        (
            format!(
                "f()\n{{\nthrow Error(\"m\", \"MyWhat\", \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[MyWhat]",
        ),
        // The `What` that the call gives as the empty text.
        (
            format!(
                "f()\n{{\nthrow Error(\"m\", \"\", \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // The `What` that the call leaves out.
        (
            format!(
                "f()\n{{\nthrow Error(\"m\", , \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // The `What` that the script writes after the object was made.
        (
            format!(
                "f()\n{{\ne := Error(\"m\")\ne.What := \"Own\"\nthrow e\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[Own]",
        ),
        // The `What` that the script writes empty after the object was made:
        // the `throw` does not name it again.
        (
            format!(
                "f()\n{{\ne := Error(\"m\")\ne.What := \"\"\nthrow e\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // An object that is not an error: the `What` is not there to read.
        (
            format!("f()\n{{\nthrow {{Message: \"plain\"}}\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH_OF_A_READ}"),
            "refused: PropertyError",
        ),
        // An object literal that carries a `What`.
        (
            format!(
                "f()\n{{\nthrow {{What: \"LitWhat\", Message: \"lit\"}}\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[LitWhat]",
        ),
        // A value that is not an object.
        (
            format!("f()\n{{\nthrow \"a text\"\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH_OF_A_READ}"),
            "refused: PropertyError",
        ),
    ] {
        assert_eq!(the_what(&script), answer, "{script}");
    }
}

/// The `What` of a failure of the runtime is the one the runtime gave it,
/// and the `throw` does not name it again.
///
/// Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of the v2-H: a
/// failure of the runtime that the script catches and throws again keeps the
/// `What` it was raised with -- the empty text for a failure that names no
/// built-in -- whatever the place of the `throw` is.
#[test]
fn the_what_of_a_failure_of_the_runtime_is_not_named_again_by_the_throw() {
    for (script, answer) in [
        // Thrown again by a function.
        (
            "f()\n{\ntry\n{\nx := 1 / 0\n}\ncatch any as e\n{\nthrow e\n}\n}\ntry\n{\nf()\n}\ncatch any as e2\n{\nMsgBox \"[\" e2.What \"]\"\n}\n"
                .to_string(),
            "[]",
        ),
        // Thrown again at the top level.
        (
            "try\n{\ntry\n{\nx := 1 / 0\n}\ncatch any as e\n{\nthrow e\n}\n}\ncatch any as e2\n{\nMsgBox \"[\" e2.What \"]\"\n}\n"
                .to_string(),
            "[]",
        ),
    ] {
        assert_eq!(the_what(&script), answer, "{script}");
    }
}
