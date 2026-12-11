//! The second batch of the defects of the v1: the answers of the official
//! binary of AutoHotkey v1.1.37.02 that the tree did not give.
//!
//! Every case here was measured on that binary through the headless build
//! (`ahk-headless/bin/v1/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
//! the text of the refusal, the line it names, what is loaded and what is not,
//! and the values that the script wrote to `*`. When the binary and the tree
//! disagree, the binary is the authority.
//!
//! The probes of the measurement are in `target/tmp/lote2`,
//! `target/tmp/lote2b` and `target/tmp/lote2c` of the worktree.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A message box the fake was asked for: the text, the title, the options and
/// the time the box waits for the person.
type TheBoxOfTheFake = (String, String, i64, Option<f64>);

/// A desktop that does nothing.
struct Fake {
    /// The boxes the fake was asked for, in the order of the questions.
    boxes: RefCell<Vec<TheBoxOfTheFake>>,
}

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {
    /// The native calls of the probes of the measurement: a library that is
    /// not there, a function that is not in a library that is there, and the
    /// default refusal of a desktop that cannot make a call.
    ///
    /// The codes that the v1 answers come from the kind of the failure, so
    /// the fake gives the kinds that the machine gives for these three calls.
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        if call.library.to_ascii_lowercase().contains("nosuchdll") {
            return Err(ahk::dll::NativeFailure::no_library(
                "the library is not there",
            ));
        }
        if call.function == "NoSuchFunction" {
            return Err(ahk::dll::NativeFailure::no_function(
                "the function is not in the library",
            ));
        }
        Err(ahk::dll::NativeFailure::invalid(
            "this fake makes no native call",
        ))
    }
}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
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
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.boxes
            .borrow_mut()
            .push((text.to_string(), title.to_string(), options, timeout));
        Ok("OK".to_string())
    }
}

/// Run a script of the v1 and answer with the report.
fn run(script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        boxes: RefCell::new(Vec::new()),
    };
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// The refusal of the load of a script of the v1.
fn the_refusal_of_the_load(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.message
}

/// The line and the column that the refusal of the load of a script of the v1
/// names.
fn the_place_of_the_refusal_of_the_load(script: &str) -> (u32, u32) {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    (error.line, error.column)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// §1. The brace that closes nothing.
///
/// Measured on the binary of v1.1.37.02: the v1 does not refuse the line at
/// once. It reads the rest of the line as a statement and defers the
/// `Unexpected "}"` behind every other refusal of the load, so the order is
/// the refusal of the rest of the line, then the refusal of the lines that
/// come after it, and only then the brace. Nothing runs when the deferred
/// refusal is the one that is reported.
#[test]
fn the_brace_that_closes_nothing_waits_for_the_rest_of_the_load() {
    // The rest of the line holds no action: it is the refusal, and it names
    // the rest of the line and not the whole line.
    for (script, text, line) in [
        ("} x", "x", 1),
        ("} 1 + 2", "1 + 2", 1),
        ("} )", ")", 1),
        ("} x\n)", "x", 1),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script}"
        );
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, line, "{script}");
    }
    // The lines that come after it are refused before the brace is.
    for (script, refusal, line) in [
        (
            "}\n)",
            "This line does not contain a recognized action.\n     Specifically: )",
            2,
        ),
        ("}\nx := (1", "Missing \")\"", 2),
        ("} x := 1\n)", "This line does not contain a recognized action.\n     Specifically: )", 2),
        (
            "x := 1\ny := 2 }\n)",
            "This line does not contain a recognized action.\n     Specifically: )",
            3,
        ),
        ("}\n}\n)", "This line does not contain a recognized action.\n     Specifically: )", 3),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, line, "{script}");
    }
    // The rest of the line is read as a statement: a call of a name that is
    // not a function is refused, and a label is not a refusal at all.
    assert_eq!(
        the_refusal_of_the_load("} f()"),
        "Call to nonexistent function.\n     Specifically: f()"
    );
    assert_eq!(the_refusal_of_the_load("} lbl:"), "Unexpected \"}\"");
    // Nothing else refuses: the brace is the refusal, and the first one of
    // them is the one that is named.
    for script in [
        "}",
        "x := 1\n}",
        "} x := 1",
        "} FileAppend, % \"ran`n\", *",
        "}\nFileAppend, % \"later`n\", *",
        "}\n}",
        "f() {\n}\n}",
    ] {
        assert_eq!(the_refusal_of_the_load(script), "Unexpected \"}\"", "{script}");
    }
    // The lines that come before the brace keep their own refusal.
    assert_eq!(
        the_refusal_of_the_load("zzz\n}\nx := 1"),
        "This line does not contain a recognized action.\n     Specifically: zzz"
    );
    // Nothing runs when the deferred refusal is the one that is reported: the
    // load is refused, so no statement of the script runs.
    assert_eq!(
        the_refusal_of_the_load("}\nFileAppend, % \"later`n\", *"),
        "Unexpected \"}\""
    );
}

/// §2. A directive between the line of a command and its section, and a
/// section closed after a directive.
///
/// Measured on the binary of v1.1.37.02: the section attaches to the line
/// that comes right before it -- the directive, and not the command -- and
/// the merged line is read again. The merged text is the one the tree already
/// makes for a command line: the body lines are trimmed, the commas of the
/// body are escaped with the escape character of the line, and the lines are
/// joined with a linefeed. A merged line that is not a directive is a line
/// that holds no action.
#[test]
fn the_section_after_a_directive_joins_the_directive() {
    // The merged line is not a directive: it holds no action.
    for (script, text, line) in [
        (
            "FileAppend, % \"cmd`n\", *\n#NoEnv\n(\nbody\n)\nFileAppend, % \"end`n\", *",
            "#NoEnvbody",
            2,
        ),
        ("#NoEnv\n(\na, b\n)", "#NoEnva`, b", 1),
        (
            "#NoEnv\n(\nline1\nline2\n)",
            "#NoEnvline1\nline2",
            1,
        ),
        ("#MaxThreadsPerHotkey\n(\n1\n)", "#MaxThreadsPerHotkey1", 1),
        ("#Include\n(\nbody\n)", "#Includebody", 1),
        // The comment lines and the blank lines between the directive and the
        // section are of no account.
        ("#NoEnv\n; a comment\n(\nbody\n)", "#NoEnvbody", 1),
        ("#NoEnv\n\n(\nbody\n)", "#NoEnvbody", 1),
        // The text that comes after the parenthesis that closes the section is
        // a part of the merged line.
        ("#NoEnv\n(\nbody\n) trailing", "#NoEnvbody trailing", 1),
        // The option `Join` joins the lines of the body.
        ("#NoEnv\n( Join`|\nline1\nline2\n)", "#NoEnvline1|line2", 1),
        // The commas are escaped with the escape character in force.
        ("#EscapeChar \\\n#NoEnv\n(\na, b\n)", "#NoEnva\\, b", 2),
        // The body of the section is an action: the merged line still holds
        // no action.
        (
            "#NoEnv\n(\nFileAppend, % \"x`n\", *\n)",
            "#NoEnvFileAppend`, % \"x`n\"`, *",
            1,
        ),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script}"
        );
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, line, "{script}");
    }
    // A merged line that is a directive is a directive: the name and the
    // argument of it are the ones of the merged text.
    for script in [
        "#MaxThreadsPerHotkey 1\n(\n2\n)",
        "#MaxThreadsPerHotkey 1\n(\n)",
        "#NoEnv\n(\n)",
        "#NoEnv\n(\n\n)",
        "#NoEnv\n#MaxThreadsPerHotkey 1\n(\nbody\n)",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script} loads"
        );
    }
    // An empty body loads and the command of the line above runs.
    let report = run("FileAppend, % \"cmd`n\", *\n#NoEnv\n(\n)\nFileAppend, % \"end`n\", *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "cmd\nend\n");
    // The refusal of the merged line comes after the refusals of the lines
    // that come before it.
    assert_eq!(
        the_refusal_of_the_load("zzz\n#NoEnv\n(\nbody\n)"),
        "This line does not contain a recognized action.\n     Specifically: zzz"
    );
}

/// §3. The quote that an escape carries inside a text of an expression.
///
/// Measured on the binary of v1.1.37.02: the escape of the v1 does not
/// protect the quote of a text, so the `FileAppend, % "a`"b", *` is refused
/// with "The following variable name contains an illegal character:" and the
/// name `b"` between double quotes.
#[test]
fn the_quote_that_an_escape_carries_inside_a_text_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend, % \"a`\"b\", *"),
        "The following variable name contains an illegal character:\n\"b\"\""
    );
    // The escapes are applied before the name is looked at.
    assert_eq!(
        the_refusal_of_the_load("Sleep, a`b"),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
}

/// §4. The `gosub` to a label that a function declares.
///
/// Measured on the binary of v1.1.37.02: the v1 refuses the label that a
/// `gosub` names and that is not there **when the script loads**, so nothing
/// of the script runs and a `try` around the `gosub` does not take it. The
/// refusal is "Target label does not exist." with the name of the label after
/// it, and it comes after the refusals of the lines of the script.
#[test]
fn the_gosub_to_a_label_that_is_not_there_is_refused_at_the_load() {
    for (script, name, line) in [
        ("f() {\n  FileAppend, % \"in f`n\", *\n  return\n}\ngosub f", "f", 5),
        ("gosub f\nreturn\nf() {\n  return\n}", "f", 1),
        ("gosub nosuch", "nosuch", 1),
        ("f() {\n  return\n}\ng() {\n  gosub f\n}", "f", 5),
        ("class c {\n  f() {\n    return\n  }\n}\ngosub f", "f", 6),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Target label does not exist.\n     Specifically: {name}"),
            "{script}"
        );
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, line, "{script}");
    }
    // The jump into a block that does not enclose it is refused the same way.
    assert_eq!(
        the_refusal_of_the_load("if (1) {\n  lbl:\n  return\n}\ngosub lbl"),
        "A Goto/Gosub must not jump into a block that doesn't enclose it."
    );
    // Nothing of the script runs: the load is refused, so the line before the
    // `gosub` writes nothing.
    assert_eq!(
        the_refusal_of_the_load("FileAppend, % \"before`n\", *\nf() {\n  return\n}\ngosub f"),
        "Target label does not exist.\n     Specifically: f"
    );
    // A `try` around the `gosub` does not take it: the load is refused.
    assert_eq!(
        the_refusal_of_the_load(
            "f() {\n  return\n}\ntry {\n  gosub f\n} catch e {\n  FileAppend, % \"caught`n\", *\n}\nFileAppend, % \"end`n\", *"
        ),
        "Target label does not exist.\n     Specifically: f"
    );
    // The refusal comes after the refusals of the lines of the script.
    assert_eq!(
        the_refusal_of_the_load("gosub f\nf() {\n  return\n}\nzzz"),
        "This line does not contain a recognized action.\n     Specifically: zzz"
    );
    // A label `f:` and a function `f()` in the same script: the `gosub` runs
    // the label.
    let report = run(
        "f() {\n  FileAppend, % \"in f`n\", *\n  return\n}\nf:\nFileAppend, % \"in label`n\", *\nreturn\ngosub f\nFileAppend, % \"after`n\", *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "in label\n");
    // A `gosub` of a function that is in the function it jumps from is not
    // refused, and a hotkey is a label.
    for script in [
        "lbl:\nreturn\nf() {\n  gosub lbl\n}\nf()",
        "f() {\n  gosub lbl\n  return\n  lbl:\n  return\n}\nf()",
        "F1::\nreturn\ngosub F1",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script} loads"
        );
    }
    // The label that a substitution builds is not checked at the load: it is
    // refused when it runs, and the lines before it ran.
    let report = run("FileAppend, % \"before`n\", *\nx = f\ngosub %x%");
    assert!(!report.ok);
    assert_eq!(the_output(&report), "before\n");
    assert_eq!(
        report.error.unwrap(),
        "Target label does not exist.\n     Specifically: f"
    );
    // The label that the substitution builds and that is not there names no
    // text.
    let report = run("FileAppend, % \"before`n\", *\ngosub %y%");
    assert!(!report.ok);
    assert_eq!(the_output(&report), "before\n");
    assert_eq!(report.error.unwrap(), "Target label does not exist.");
}

/// §5. The failure of a command at run time.
///
/// Measured on the binary of v1.1.37.02: inside a `try` the v1 throws -- the
/// `What` is the command, the `Message` is the value of the failure and the
/// `Extra` is empty -- and outside a `try` it only sets the `ErrorLevel`.
#[test]
fn the_failure_of_a_command_throws_inside_a_try() {
    for (command, what, message) in [
        (
            "DllCall(\"kernel32.dll\\NoSuchFunction\")",
            "DllCall",
            "-4",
        ),
        ("DllCall(\"NoSuchDll_zz.dll\\Func\")", "DllCall", "-3"),
        ("DllCall(\"kernel32.dll\\GetTickCount\", \"ZZ\")", "DllCall", "-2"),
        (
            "f := FileOpen(\"C:\\no\\such\\file\\zz.txt\", \"r\")",
            "FileOpen",
            "Failed to open file.",
        ),
        ("FileRead, x, C:\\no\\such\\file\\zz.txt", "FileRead", "1"),
        ("SoundPlay, C:\\no\\such\\file\\zz.wav", "SoundPlay", "1"),
        ("Drive, Eject, Z:\\", "Drive", "1"),
    ] {
        let script = format!(
            "try {{\n  {command}\n}} catch e {{\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \"`n\", *\n}}\nFileAppend, % \"end`n\", *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("What={what} Message={message} Extra=\nend\n"),
            "{command}"
        );
    }
}

/// §5. Outside a `try` the failure of a command only sets the `ErrorLevel`.
#[test]
fn the_failure_of_a_command_outside_a_try_sets_the_error_level() {
    let report = run(concat!(
        "r1 := DllCall(\"kernel32.dll\\NoSuchFunction\")\n",
        "FileAppend, % \"missingfunc r=[\" r1 \"] el=\" ErrorLevel \"`n\", *\n",
        "r2 := DllCall(\"NoSuchDll_zz.dll\\Func\")\n",
        "FileAppend, % \"missingdll r=[\" r2 \"] el=\" ErrorLevel \"`n\", *\n",
        "r3 := DllCall(\"kernel32.dll\\GetTickCount\", \"ZZ\")\n",
        "FileAppend, % \"badtype r=[\" r3 \"] el=\" ErrorLevel \"`n\", *\n",
        "f := FileOpen(\"C:\\no\\such\\file\\zz.txt\", \"r\")\n",
        "FileAppend, % \"fileopen f=[\" f \"] el=\" ErrorLevel \"`n\", *\n",
        "FileRead, x, C:\\no\\such\\file\\zz.txt\n",
        "FileAppend, % \"fileread x=[\" x \"] el=\" ErrorLevel \"`n\", *\n",
        "SoundPlay, C:\\no\\such\\file\\zz.wav\n",
        "FileAppend, % \"soundplay el=\" ErrorLevel \"`n\", *\n",
        "Drive, Eject, Z:\\\n",
        "FileAppend, % \"drive el=\" ErrorLevel \"`n\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        concat!(
            "missingfunc r=[] el=-4\n",
            "missingdll r=[] el=-3\n",
            "badtype r=[] el=-2\n",
            "fileopen f=[0] el=0\n",
            "fileread x=[] el=1\n",
            "soundplay el=1\n",
            "drive el=1\n",
        )
    );
}
