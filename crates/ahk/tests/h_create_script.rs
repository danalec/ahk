//! `CreateScript` of the AHK_H under the two gates, against a machine of
//! the test that keeps the files of the script.
//!
//! **What was measured** (2026-12-06, on the two releases of the fork,
//! through `scripts/h5-threads-probes/launcher.py`, which runs the binary on
//! a desktop that is not the interactive one; every run of that round
//! answered `violations=0`; the probes are in `scripts/h5-critical-probes`):
//!
//! - both releases answer `CreateScript` as a function of a script (`IsFunc`
//!   is 0 on the v1-H and the read of the v2-H answers "Variable not found.")
//!   and the call works;
//! - a **text** is answered with a line break after every line of it:
//!   `CreateScript("x := 1")` is `x := 1` and a line break (seven letters),
//!   two lines answer fourteen, a text that ends with a line break answers
//!   the same as the one that does not, and the empty text answers the empty
//!   text;
//! - a **span of two labels** (`Start:End`) is read from the file of the
//!   script and answers a line break and then the lines from the line of the
//!   first label to the line before the second one, each with a line break
//!   of its own; the blank lines before the second label are in it, an empty
//!   span answers the line of the first label alone, and the names are
//!   matched without regard to the case. A span that is not there -- a label
//!   that is missing, or a second label that comes before the first one --
//!   and a span of two labels of an **included** file answer the empty text
//!   on the v1-H and a line break on the v2-H;
//! - a **function** (`TheFunc{}`) is read from the file of the script and
//!   from the files it includes, and answers a line break and then the lines
//!   of the function, from the line of its name to the line of the brace
//!   that closes it, followed by the blank lines that come after it. The end
//!   of the answer is the one of the gate: the v1-H answers a carriage
//!   return and a line break and the v2-H two line breaks; when the function
//!   is the last thing of its file, both answer line breaks alone -- four of
//!   them when the file ends with a line break and three when it does not. A
//!   function of an included file is answered by the v2-H the way a function
//!   of the script is, and by the v1-H with a line break in place of the
//!   carriage return and the line break. A function that is not there
//!   answers a line break on the v1-H and throws `PCRE execution error.` on
//!   the v2-H;
//! - **the parameters**: the v1-H takes two and refuses a third at the load
//!   with "Too many parameters passed to function.", and the v2-H takes
//!   three and refuses a fourth with the same text; the path that is given
//!   does not change the file the span or the function is read from, and
//!   the password does not change the answer. A call with no argument is
//!   refused at the load by the v1-H with "Too few parameters passed to
//!   function." and answers "Missing a required parameter." on the v2-H.
//!
//! **What the tree answers:** the same answers, out of the file of the
//! script and out of the files it includes.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::time::Duration;

/// The path of the file of the script of the tests.
const THE_SCRIPT: &str = "C:\\probe\\script.ahk";

/// The file of the script of the tests: the shapes of the probes of the two
/// releases -- a function that a label follows at once, one that a blank
/// line follows, one that two blank lines follow, and one at the end of the
/// file -- and three spans of two labels.
const THE_FILE_OF_THE_SCRIPT: &str = "#NoTrayIcon\n\
#Include shape.ahk\n\
F1(a)\n\
{\n\
\tReturn a\n\
}\n\
S1:\n\
x := 1\n\
E1:\n\
\n\
F2(a)\n\
{\n\
\tReturn a\n\
}\n\
\n\
S2:\n\
E2:\n\
\n\
F3(a)\n\
{\n\
\tReturn a\n\
}\n\
\n\
\n\
S3:\n\
y := 2\n\
z := 3\n\
\n\
E3:\n\
\n\
F4(a)\n\
{\n\
\tReturn a\n\
}\n";

/// The file the script of the tests includes: a function that a blank line
/// and a label follow, and a span of two labels of its own.
const THE_FILE_OF_THE_INCLUDE: &str = "SpanFunc(a, b)\n\
{\n\
\tReturn a * b\n\
}\n\
\n\
SpanStart:\n\
x := SpanFunc(2, 3)\n\
SpanEnd:\n";

/// A file the script of the tests does not include: the span of two labels
/// of it is not read, the way the releases do not read it.
const THE_FILE_OF_ANOTHER_SCRIPT: &str = "OtherStart:\n\
y := 1\n\
OtherEnd:\n";

/// The desktop of the tests: a machine of the test that keeps the files the
/// script reads.
#[derive(Debug, Default)]
struct Fake {
    /// The files of the machine, by their path.
    files: BTreeMap<String, String>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        match self.files.get(path) {
            Some(text) => Ok(text.clone().into_bytes()),
            None => Err(format!("there is no file {path}")),
        }
    }

    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for Fake {}
impl Native for Fake {}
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

/// The machine of the tests, with the files of the script.
fn the_machine() -> Fake {
    let mut files = BTreeMap::new();
    files.insert(THE_SCRIPT.to_string(), THE_FILE_OF_THE_SCRIPT.to_string());
    files.insert(
        "C:\\probe\\shape.ahk".to_string(),
        THE_FILE_OF_THE_INCLUDE.to_string(),
    );
    files.insert(
        "C:\\other\\file.ahk".to_string(),
        THE_FILE_OF_ANOTHER_SCRIPT.to_string(),
    );
    Fake { files }
}

/// The two gates, and the way each one writes a line of its answer.
fn the_gates() -> [(&'static str, &'static dyn Dialect, &'static str); 2] {
    [
        ("h1", ahk::dialect::h1(), "FileAppend, %out%, *\n"),
        ("h2", ahk::dialect::h2(), "FileAppend(out, \"*\")\n"),
    ]
}

/// Run a script of a gate against the machine of the tests, with the path of
/// the file of the script.
fn run(source: &str, dialect: &'static dyn Dialect, path: Option<&str>) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut fake = the_machine();
    let mut runtime = Runtime::new(&mut fake, Duration::from_secs(60)).with_dialect(dialect);
    if let Some(path) = path {
        runtime = runtime.with_script_path(path);
    }
    runtime.run(&statements)
}

/// The answer of `CreateScript` for the arguments given, with every line
/// break of it written out: the script replaces the carriage return with
/// `<CR>` and the line break with `<LF>`, and the answer is between the
/// brackets.
fn the_answer_of(arguments: &str, gate: &str, dialect: &'static dyn Dialect) -> String {
    let write = if gate == "h1" {
        "FileAppend, %out%, *\n"
    } else {
        "FileAppend(out, \"*\")\n"
    };
    let report = run(
        &format!(
            "s := CreateScript({arguments})\n\
             t := StrReplace(s, \"`r\", \"<CR>\")\n\
             t := StrReplace(t, \"`n\", \"<LF>\")\n\
             out := \"[\" t \"]\"\n\
             {write}"
        ),
        dialect,
        Some(THE_SCRIPT),
    );
    assert!(report.ok, "{gate} did not run: {:?}", report.error);
    report.output.first().cloned().unwrap_or_default()
}

/// The reason a script was refused, at the load or at the run.
fn the_refusal_of(source: &str, dialect: &'static dyn Dialect) -> String {
    match ahk::parse_with(source, dialect) {
        Err(error) => format!("{error:?}"),
        Ok(statements) => {
            let mut fake = the_machine();
            let report = Runtime::new(&mut fake, Duration::from_secs(60))
                .with_dialect(dialect)
                .with_script_path(THE_SCRIPT)
                .run(&statements);
            assert!(!report.ok, "the script was not refused: {:?}", report.output);
            report.error.unwrap_or_default()
        }
    }
}

/// A text is answered with a line break after every line of it: seven
/// letters for one line, fourteen for two, the same when the text ends with
/// a line break, and the empty text for the empty text.
#[test]
fn a_text_is_answered_with_a_line_break_after_every_line() {
    for (gate, dialect, _) in the_gates() {
        assert_eq!(
            the_answer_of("\"x := 1\"", gate, dialect),
            "[x := 1<LF>]",
            "{gate} answered one line"
        );
        assert_eq!(
            the_answer_of("\"x := 1`ny := 2\"", gate, dialect),
            "[x := 1<LF>y := 2<LF>]",
            "{gate} answered two lines"
        );
        assert_eq!(
            the_answer_of("\"x := 1`n\"", gate, dialect),
            "[x := 1<LF>]",
            "{gate} answered a text that ends with a line break"
        );
        assert_eq!(
            the_answer_of("\"\"", gate, dialect),
            "[]",
            "{gate} answered the empty text"
        );
    }
}

/// The span of two labels is read from the file of the script: a line break
/// and then the lines from the line of the first label to the line before
/// the second one, the blank lines before the second label included, and the
/// names are matched without regard to the case.
#[test]
fn the_span_of_two_labels_is_read_from_the_file_of_the_script() {
    for (gate, dialect, _) in the_gates() {
        assert_eq!(
            the_answer_of("\"S1:E1\"", gate, dialect),
            "[<LF>S1:<LF>x := 1<LF>]",
            "{gate} answered the span of S1 and E1"
        );
        assert_eq!(
            the_answer_of("\"s1:e1\"", gate, dialect),
            "[<LF>S1:<LF>x := 1<LF>]",
            "{gate} answered the span of the names in another case"
        );
        assert_eq!(
            the_answer_of("\"S2:E2\"", gate, dialect),
            "[<LF>S2:<LF>]",
            "{gate} answered the empty span"
        );
        assert_eq!(
            the_answer_of("\"S3:E3\"", gate, dialect),
            "[<LF>S3:<LF>y := 2<LF>z := 3<LF><LF>]",
            "{gate} answered the span that holds a blank line"
        );
    }
}

/// A span that is not there answers the empty text on the h1 and a line
/// break on the h2: a label that is missing, a second label that comes
/// before the first one, and the two labels of an included file.
#[test]
fn a_span_that_is_not_there_answers_the_empty_text_or_a_line_break() {
    for (gate, dialect, _) in the_gates() {
        let expected = if gate == "h1" { "[]" } else { "[<LF>]" };
        for argument in [
            "\"NoStart:End\"",
            "\"S1:NoEnd\"",
            "\"E1:S1\"",
            "\"SpanStart:SpanEnd\"",
        ] {
            assert_eq!(
                the_answer_of(argument, gate, dialect),
                expected,
                "{gate} answered the span {argument}"
            );
        }
    }
}

/// A function is read from the file of the script: a line break and then the
/// lines of the function and the blank lines that follow it, with the end of
/// the gate -- a carriage return and a line break on the h1, two line breaks
/// on the h2 -- and four line breaks when the function is the last thing of
/// its file.
#[test]
fn a_function_is_read_from_the_file_of_the_script() {
    for (gate, dialect, _) in the_gates() {
        let end = if gate == "h1" { "<CR><LF>" } else { "<LF><LF>" };
        assert_eq!(
            the_answer_of("\"F1{}\"", gate, dialect),
            format!("[<LF>F1(a)<LF>{{<LF>\tReturn a<LF>}}{end}]"),
            "{gate} answered a function that a label follows"
        );
        assert_eq!(
            the_answer_of("\"F2{}\"", gate, dialect),
            format!("[<LF>F2(a)<LF>{{<LF>\tReturn a<LF>}}<LF>{end}]"),
            "{gate} answered a function that a blank line follows"
        );
        assert_eq!(
            the_answer_of("\"F3{}\"", gate, dialect),
            format!("[<LF>F3(a)<LF>{{<LF>\tReturn a<LF>}}<LF><LF>{end}]"),
            "{gate} answered a function that two blank lines follow"
        );
        // The last thing of the file: four line breaks, on both gates.
        assert_eq!(
            the_answer_of("\"F4{}\"", gate, dialect),
            "[<LF>F4(a)<LF>{<LF>\tReturn a<LF>}<LF><LF><LF><LF>]",
            "{gate} answered the function at the end of the file"
        );
    }
}

/// A function of an included file is read as well: the h2 answers it the way
/// it answers a function of the script, and the h1 with a line break in
/// place of the carriage return and the line break.
#[test]
fn a_function_of_an_included_file_is_read_as_well() {
    let (report, _) = (
        the_answer_of("\"SpanFunc{}\"", "h1", ahk::dialect::h1()),
        (),
    );
    assert_eq!(
        report, "[<LF>SpanFunc(a, b)<LF>{<LF>\tReturn a * b<LF>}<LF><LF>]",
        "h1 answered the function of the included file"
    );
    assert_eq!(
        the_answer_of("\"SpanFunc{}\"", "h2", ahk::dialect::h2()),
        "[<LF>SpanFunc(a, b)<LF>{<LF>\tReturn a * b<LF>}<LF><LF><LF>]",
        "h2 answered the function of the included file"
    );
}

/// A function that is not there answers a line break on the h1 and throws
/// `PCRE execution error.` on the h2.
#[test]
fn a_function_that_is_not_there_answers_a_line_break_or_throws() {
    assert_eq!(
        the_answer_of("\"NoFunc{}\"", "h1", ahk::dialect::h1()),
        "[<LF>]",
        "h1 answered a function that is not there"
    );
    let reason = the_refusal_of("s := CreateScript(\"NoFunc{}\")\n", ahk::dialect::h2());
    assert_eq!(
        reason, "PCRE execution error.",
        "h2 refused a function that is not there with another reason"
    );
}

/// The path that is given does not change the file the span is read from,
/// and the password does not change the answer.
#[test]
fn the_path_and_the_password_do_not_change_the_answer() {
    for (gate, dialect, _) in the_gates() {
        assert_eq!(
            the_answer_of("\"S1:E1\", \"C:\\other\\file.ahk\"", gate, dialect),
            "[<LF>S1:<LF>x := 1<LF>]",
            "{gate} answered the span with the path of another file"
        );
        let expected = if gate == "h1" { "[]" } else { "[<LF>]" };
        assert_eq!(
            the_answer_of(
                "\"OtherStart:OtherEnd\", \"C:\\other\\file.ahk\"",
                gate,
                dialect
            ),
            expected,
            "{gate} answered the span of two labels of another file"
        );
        if gate == "h2" {
            assert_eq!(
                the_answer_of("\"S1:E1\", \"\", \"secret\"", gate, dialect),
                "[<LF>S1:<LF>x := 1<LF>]",
                "{gate} answered the span with a password"
            );
        }
    }
}

/// The number of the parameters: the h1 takes two and refuses a third, the
/// h2 takes three and refuses a fourth, and a call with no argument is
/// refused by both.
#[test]
fn the_number_of_the_parameters_is_the_one_of_the_gate() {
    let reason = the_refusal_of(
        "s := CreateScript(\"x := 1\", \"C:\\probe\\script.ahk\", \"secret\")\n",
        ahk::dialect::h1(),
    );
    assert!(
        reason.contains("Too many parameters passed to function."),
        "h1 refused three parameters with another reason: {reason}"
    );
    let reason = the_refusal_of(
        "s := CreateScript(\"x := 1\", \"C:\\probe\\script.ahk\", \"secret\", \"one more\")\n",
        ahk::dialect::h2(),
    );
    assert!(
        reason.contains("Too many parameters passed to function."),
        "h2 refused four parameters with another reason: {reason}"
    );
    let reason = the_refusal_of("s := CreateScript()\n", ahk::dialect::h1());
    assert!(
        reason.contains("Too few parameters passed to function."),
        "h1 refused a call with no argument with another reason: {reason}"
    );
    let reason = the_refusal_of("s := CreateScript()\n", ahk::dialect::h2());
    assert!(
        reason.contains("Missing a required parameter."),
        "h2 refused a call with no argument with another reason: {reason}"
    );
}

/// A run that was given no file of the script is refused for a span and for
/// a function: the releases read the file of the script.
#[test]
fn a_run_without_the_file_of_the_script_is_refused_for_a_span_and_a_function() {
    for (gate, dialect, _) in the_gates() {
        for argument in ["\"S1:E1\"", "\"F1{}\""] {
            let statements = ahk::parse_with(
                &format!("s := CreateScript({argument})\n"),
                dialect,
            )
            .expect("the script loads");
            let mut fake = the_machine();
            let report = Runtime::new(&mut fake, Duration::from_secs(60))
                .with_dialect(dialect)
                .run(&statements);
            assert!(!report.ok, "{gate} was not refused for {argument}");
            let reason = report.error.unwrap_or_default();
            assert!(
                reason.contains("measured on the two releases"),
                "{gate} refused {argument} without the measured reason: {reason}"
            );
        }
    }
}
