//! The `What` of an `Exception` of the v1 that the call does not give one.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 and on the binary of the v1-H of the fork, both run through the
//! launcher that keeps the probe on a desktop of its own: the name is the one
//! of the place the object is **made** in -- the innermost function or method,
//! the innermost subroutine of a label when no function runs, and the empty
//! text at the top level of the script -- and the `throw` does not change it.
//! When the binary and the tree disagree, the binary is the authority.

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

/// Run a script of the v1, and answer with the report.
fn run(script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// The `What` that the script writes, in brackets.
fn the_what(script: &str) -> String {
    let report = run(script);
    assert!(report.ok, "{script}: {:?}", report.error);
    report.output.concat()
}

/// The `catch` that writes the `What` of the value it took.
const THE_CATCH: &str = "catch e\n{\nFileAppend, % \"[\" e.What \"]\", *\n}\n";

/// The `What` of an `Exception` whose call gives none is the name of the
/// thing that runs where the object is made.
///
/// Measured on the binaries of v1.1.37.02 and of the v1-H: the `What` is the
/// name of the innermost function or method -- the name of a method of the v1
/// has no `Prototype` in it, "C1.M", and the name is the one of the class the
/// method is defined in --, the name of the innermost subroutine of a label
/// when no function runs, and the empty text at the top level of the script.
/// The name is the one of the place the object is made in: an object that is
/// made in a function and thrown at the top level keeps the name of the
/// function, and one that is made at the top level and thrown in a function
/// keeps none. An object that is never thrown carries the name already.
#[test]
fn the_what_of_an_exception_that_is_made_is_the_name_of_the_place_it_is_made_in() {
    for (script, answer) in [
        // The top level of the script.
        (
            format!("try\n{{\nthrow Exception(\"m\")\n}}\n{THE_CATCH}"),
            "[]",
        ),
        // A function.
        (
            format!(
                "f()\n{{\nthrow Exception(\"m\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // The innermost function of a chain.
        (
            format!(
                "inner()\n{{\nthrow Exception(\"m\")\n}}\nouter()\n{{\ninner()\n}}\ntry\n{{\nouter()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // Made in the innermost function, thrown by the caller.
        (
            format!(
                "inner()\n{{\nreturn Exception(\"m\")\n}}\nouter()\n{{\ne := inner()\nthrow e\n}}\ntry\n{{\nouter()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // Made in a function, thrown at the top level.
        (
            format!(
                "make()\n{{\nreturn Exception(\"m\")\n}}\ntry\n{{\nthrow make()\n}}\n{THE_CATCH}"
            ),
            "[make]",
        ),
        // Made at the top level, thrown in a function.
        (
            format!(
                "top := Exception(\"m\")\nthrower()\n{{\nglobal top\nthrow top\n}}\ntry\n{{\nthrower()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // An object that is never thrown.
        (
            "f()\n{\nreturn Exception(\"m\")\n}\ne := f()\nFileAppend, % \"[\" e.What \"]\", *\n"
                .to_string(),
            "[f]",
        ),
        // An object of the top level that is never thrown.
        (
            "e := Exception(\"m\")\nFileAppend, % \"[\" e.What \"]\", *\n".to_string(),
            "[]",
        ),
        // Thrown in a function, caught, and thrown again at the top level.
        (
            "first()\n{\nthrow Exception(\"m\")\n}\ntry\n{\ntry\n{\nfirst()\n}\ncatch e\n{\nthrow e\n}\n}\ncatch e2\n{\nFileAppend, % \"[\" e2.What \"]\", *\n}\n"
                .to_string(),
            "[first]",
        ),
        // The name is the one the script wrote.
        (
            format!(
                "MyFunc()\n{{\nthrow Exception(\"m\")\n}}\ntry\n{{\nMyFunc()\n}}\n{THE_CATCH}"
            ),
            "[MyFunc]",
        ),
        // The call through a variable that holds the name.
        (
            format!(
                "inner()\n{{\nthrow Exception(\"m\")\n}}\ntry\n{{\nf := \"inner\"\n%f%()\n}}\n{THE_CATCH}"
            ),
            "[inner]",
        ),
        // A method of a class.
        (
            format!(
                "class C\n{{\nM()\n{{\nthrow Exception(\"m\")\n}}\n}}\ntry\n{{\no := new C\n\no.M()\n}}\n{THE_CATCH}"
            ),
            "[C.M]",
        ),
        // The method of the class it is defined in, and not of the class of
        // the object.
        (
            format!(
                "class Base\n{{\nB()\n{{\nthrow Exception(\"m\")\n}}\n}}\nclass Derived extends Base\n{{\n}}\ntry\n{{\no := new Derived\n\no.B()\n}}\n{THE_CATCH}"
            ),
            "[Base.B]",
        ),
        // The constructor of a class.
        (
            format!(
                "class C\n{{\n__New()\n{{\nthrow Exception(\"m\")\n}}\n}}\ntry\n{{\no := new C\n}}\n{THE_CATCH}"
            ),
            "[C.__New]",
        ),
        // The `__Get` of a class.
        (
            format!(
                "class C\n{{\n__Get(name)\n{{\nthrow Exception(\"m\")\n}}\n}}\ntry\n{{\no := new C\n\nv := o.Foo\n}}\n{THE_CATCH}"
            ),
            "[C.__Get]",
        ),
        // A method that another method of the same class calls.
        (
            format!(
                "class C\n{{\nInner()\n{{\nthrow Exception(\"m\")\n}}\nOuter()\n{{\nthis.Inner()\n}}\n}}\ntry\n{{\no := new C\n\no.Outer()\n}}\n{THE_CATCH}"
            ),
            "[C.Inner]",
        ),
        // A function that a method calls.
        (
            format!(
                "f()\n{{\nthrow Exception(\"m\")\n}}\nclass C\n{{\nM()\n{{\nf()\n}}\n}}\ntry\n{{\no := new C\n\no.M()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // The subroutine of a label of the top level.
        (
            format!(
                "Gosub, Sub\nExitApp\n\nSub:\ntry\n{{\nthrow Exception(\"m\")\n}}\n{THE_CATCH}return\n"
            ),
            "[Sub]",
        ),
        // The innermost subroutine of a Gosub that another Gosub runs.
        (
            format!(
                "Gosub, OuterLabel\nExitApp\n\nOuterLabel:\nGosub, InnerLabel\nreturn\n\nInnerLabel:\ntry\n{{\nthrow Exception(\"m\")\n}}\n{THE_CATCH}return\n"
            ),
            "[InnerLabel]",
        ),
    ] {
        assert_eq!(the_what(&script), answer, "{script}");
    }
}

/// The `What` that the call gives is the `What` of the object, and a value
/// that is not an `Exception` is not named.
///
/// Measured on the binaries of v1.1.37.02 and of the v1-H: the `What` that
/// the call gives is kept, even when it is the empty text; the `What` that the
/// call leaves out is the name of the place the object is made in, whatever
/// the arguments that come after it are; a `What` that the script writes after
/// the object was made is kept, and one that it writes empty is not named
/// again by the `throw`; and an object that is not an `Exception` carries no
/// name at all.
#[test]
fn the_what_that_the_call_gives_is_kept_and_a_value_that_is_not_an_exception_is_not_named() {
    for (script, answer) in [
        // The `What` that the call gives.
        (
            format!(
                "f()\n{{\nthrow Exception(\"m\", \"MyWhat\", \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[MyWhat]",
        ),
        // The `What` that the call gives as the empty text.
        (
            format!(
                "f()\n{{\nthrow Exception(\"m\", \"\", \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // The `What` that the call leaves out.
        (
            format!(
                "f()\n{{\nthrow Exception(\"m\", , \"MyExtra\")\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[f]",
        ),
        // The `What` that the script writes after the object was made.
        (
            format!(
                "f()\n{{\ne := Exception(\"m\")\ne.What := \"Own\"\nthrow e\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[Own]",
        ),
        // The `What` that the script writes empty after the object was made:
        // the `throw` does not name it again.
        (
            format!(
                "f()\n{{\ne := Exception(\"m\")\ne.What := \"\"\nthrow e\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"
            ),
            "[]",
        ),
        // An object that is not an `Exception`.
        (
            format!("f()\n{{\nthrow {{Message: \"plain\"}}\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"),
            "[]",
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
            format!("f()\n{{\nthrow \"a text\"\n}}\ntry\n{{\nf()\n}}\n{THE_CATCH}"),
            "[]",
        ),
    ] {
        assert_eq!(the_what(&script), answer, "{script}");
    }
}
