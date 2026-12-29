//! The `SplashImage` of the v2-H: a function of a script, the one of the
//! library of the resources of the release (`*LIB\SPLASHIMAGE.AHK`).
//!
//! **Measured on the release of the v2-H** through
//! `scripts/h5-threads-probes/launcher.py` -- the probes are in
//! `scripts/contract-close-probes`:
//!
//! * the name reads as a `Func` (`Type(SplashImage)` is `Func`), and the
//!   command form `SplashImage, On` is refused at the load with "Function
//!   calls require a space or "(".  Use comma only between parameters.";
//! * the arity is the one of the library: a call with no parameter fails at
//!   the run with "Missing a required parameter." and a call with seven --
//!   one more than the six of the definition
//!   `SplashImage(aImageFile, aOptions := "", aSubText := "", aMainText := "",
//!   aTitle := "", aFontName := "")` -- with "Too many parameters passed to
//!   function.";
//! * **every call with one to six parameters fails at the run** with "This
//!   variable has not been assigned a value.": the library reads
//!   `SplashImage_Struct` in the initializer of its statics, and the release
//!   never assigns it -- the load of the library carries the warning "This
//!   variable appears to never be assigned a value. Specifically: local
//!   SplashImage_Struct". `Off`, `Show`, a file that is not there and the
//!   letters of the options all fail the same way, before the library reads
//!   the first parameter.
//!
//! The tree carries the name and the answers of the release: it does not
//! carry the library of the resources, and the call answers the failure the
//! release answers. The `Extra` of the failure of the release is
//! `local SplashImage_Struct` and its `File` is `*LIB\SPLASHIMAGE.AHK`; the
//! failure of the tree carries its own file and no `Extra`.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the name is a function of a script that
/// shows no window.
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
    report
        .output
        .join("")
        .lines()
        .nth(index)
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_name_of_the_h2_is_a_function_of_a_script() {
    let source = "FileAppend(Type(SplashImage), \"*\")\n";
    let report = run(source, ahk::dialect::h2()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Func");
}

#[test]
fn the_command_form_is_refused_at_the_load() {
    // The release refuses the command form at the load: the name is a
    // function, and a function is not written with a comma.
    let source = "probe() {\n    SplashImage, On\n}\n";
    let error = ahk::parse_with(source, ahk::dialect::h2())
        .expect_err("the command form is refused at the load");
    assert_eq!(
        error.message,
        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: SplashImage, On"
    );
}

#[test]
fn a_call_with_no_parameter_asks_for_the_first_one() {
    let source = "\
out := \"\"\n\
try {\n\
    x := SplashImage()\n\
    out .= \"value \" x \"`n\"\n\
} catch as e {\n\
    out .= e.Message \"`n\"\n\
}\n\
FileAppend(out, \"*\")\n";
    let report = run(source, ahk::dialect::h2()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Missing a required parameter.");
}

#[test]
fn a_call_with_seven_parameters_is_too_many() {
    let source = "\
out := \"\"\n\
try {\n\
    x := SplashImage(\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\")\n\
    out .= \"value \" x \"`n\"\n\
} catch as e {\n\
    out .= e.Message \"`n\"\n\
}\n\
FileAppend(out, \"*\")\n";
    let report = run(source, ahk::dialect::h2()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Too many parameters passed to function.");
}

#[test]
fn every_call_with_one_to_six_parameters_answers_the_failure_of_the_library() {
    // `Off`, `Show`, a file that is not there, the letters of the options
    // and a letter that is no option of the page: the release fails the same
    // way for all of them, and so does the tree.
    for arguments in [
        "\"Off\"",
        "\"Show\"",
        "\"no-such-image.bmp\"",
        "\"no-such-image.bmp\", \"abcFMprtwhxyz\"",
        "\"no-such-image.bmp\", \"q\"",
        "\"a\", \"b\", \"c\", \"d\", \"e\", \"f\"",
    ] {
        let source = format!(
            "out := \"\"\ntry {{\n    x := SplashImage({arguments})\n    out .= \"value \" x \"`n\"\n}} catch as e {{\n    out .= e.Message \"`n\"\n}}\nFileAppend(out, \"*\")\n"
        );
        let report = run(&source, ahk::dialect::h2()).expect("the script loads");
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            line(&report, 0),
            "This variable has not been assigned a value.",
            "the arguments are {arguments}"
        );
    }
}

#[test]
fn the_plain_v2_does_not_see_the_name() {
    // The v2 has no `SplashImage`: the row of the contract is the one of the
    // v2-H alone, and the name of the v2 is a variable that was never
    // assigned. The h1 answers its own command, which is not this function.
    let report = run("x := SplashImage(\"Off\")\n", ahk::dialect::v2()).expect("the v2 loads it");
    assert!(!report.ok, "the v2 answered the name of the h2");
    let report = run("SplashImage, Off\n", ahk::dialect::h1()).expect("the h1 loads the command");
    assert!(report.ok, "{:?}", report.error);
}
