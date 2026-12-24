//! The decision D6 of the plan of the AHK_H: `ThreadObj` under the h2, the
//! `A_ParentThread` of a thread, and `ObjShare` -- the proxy of the tree
//! over the queue of the threads, where the fork answers a `ComObject`.
//!
//! **What was measured** (2026-12-06, on the two releases of the fork,
//! through `scripts/h5-threads-probes/launcher.py`, which runs the binary
//! on a desktop that is not the interactive one; every run of that round
//! answered `violations=0`; the probes are in `scripts/d6-proxy-probes`):
//!
//! - `ThreadObj(script, cmdLine, title)` of the v2-H answers a **ComObject**
//!   (`isobject=yes`, `Type` = `ComObject`, no enumerable keys) in 0 to
//!   16 ms, and it **prepends three lines** to the script of the thread --
//!   `A_ParentThread := ObjShare(<number>)`, `NumPut("PTR",
//!   ObjShare(ThreadObj.New()), <the address of the global pObjShare of the
//!   caller>)` and `SetEvent(<handle>)` -- so the first statement of the
//!   script is at line 12 where it was written at line 9. A script that
//!   begins with a directive does not load in the thread, and the call
//!   answers the **empty text** after ~2000 ms (the second of the export and
//!   the second of the library). A call with four arguments is refused at
//!   the load with "Too many parameters passed to function. / Specifically:
//!   ThreadObj.Call". The v1-H refuses the name at the load with "Call to
//!   nonexistent function.";
//! - **the property syntax reads and writes the globals of the thread**:
//!   `thread.tzz` answers 5 where the thread has `tzz := 5`;
//!   `thread.A_AhkVersion` answers the version of the thread; a name the
//!   thread does not have -- a global of the caller included -- is refused
//!   with `Variable not found.`; `thread.tzz := 9` writes the global of the
//!   thread, and the write of a name the thread does not have is refused
//!   the same way;
//! - **the calls**: `.Call("f", "1", "2")` answers `thread 1|2`, the
//!   function of the thread, and a function that is not in the thread is
//!   refused with `Variable not found.`; `.PostCall` is **refused at the
//!   run** with `Parameter #1 of SetTimer requires an object, but received
//!   a String.` -- the library of the fork passes a text to `SetTimer`, and
//!   nothing is posted; `.FuncPtr("f")` and `.LabelPtr("mylabel")` answer a
//!   **number** (an address) and **0** for a name that is not there, and the
//!   number is not callable; `.Exec(code)` answers the **empty text** and
//!   the code ran in the thread; `.AddScript(code, 1)` answers a **number**
//!   and the code ran; `.ExitApp()` answers the **empty text** and ends the
//!   **thread** -- the caller goes on, and the proxy answers
//!   `(0x80010012) The callee ... is not available and disappeared`;
//! - **`ThreadObj(object)`** answers 1 when the object is the proxy of a
//!   thread (its `A_ScriptHwnd` is not 0) and 0 for `{}` and for `Map()`;
//! - **`A_ParentThread`** exists in a thread alone -- on the main thread the
//!   name is `Variable not found.` -- and it is a **ComObject**:
//!   concatenating it answers `Expected a String but got a ComObject.` It
//!   is the proxy of an object of the **caller**: it reads the globals of
//!   the caller (`A_ParentThread.pzz` answered 5) and refuses the globals
//!   of the thread with `Variable not found.`; it calls the functions of
//!   the caller (`A_ParentThread.Call("pf", "1", "2")` answered
//!   `parent 1|2`); and it writes the globals of the caller --
//!   `A_ParentThread.pzz := 9` was read as 9 by the caller, and the write of
//!   a global the caller does not have was refused;
//! - **`ObjShare`** is a function of a script in both releases (reading the
//!   name answers `Func` on the v2-H, and the call of it works without the
//!   library included by hand). `ObjShare(object)` answers an **Integer**
//!   (`isobject=0`), and `ObjShare(that number)` answers a **ComObject**.
//!   Through it the property of the object is read (`.zz` answered 5) and a
//!   property that is not there is refused with `This value of type
//!   "ComObject" has no property named "nosuch".`; a method of the object is
//!   called (`.Call("1","2")` answered `called 1|2`, `.Add(3)` answered 8);
//!   a write through it is seen by the object (`.zz := 9`); concatenating it
//!   answers `Expected a String but got a ComObject.`; and enumerating its
//!   keys fails with `(0x80020009) Exception occurred.` A value that is
//!   neither an object nor the number of a marshalled object answers a
//!   message box `ObjShare: LResult Object could not be created`.
//!
//! **What the tree answers that the fork does not:** the answer of
//! `ThreadObj`, `A_ParentThread` and `ObjShare` is an object of the tree and
//! not a `ComObject` -- the tree has no COM object for it, and the decision
//! D6 is the proxy over the queue of the threads, which carries every answer
//! that does not depend on COM. The tree writes no line before the script of
//! the thread, so a script that begins with a directive loads in the thread
//! of the tree, where the fork answers the empty text. `ObjShare` of a value
//! that is neither an object nor a token is refused with the reason, where
//! the fork opens a message box and blocks.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::h::threads::live::{TheScript, TheThread};
use ahk::runtime::{Report, Runtime};
use std::sync::Arc;
use std::time::Duration;

/// The script the threads of these cases run: it has a global, a function
/// and a label, it stays alive, and it writes what it saw of the parent
/// into its own globals.
const THE_SCRIPT_OF_THE_THREAD: &str = "tzz := 5\n\
yy := 0\n\
ww := 0\n\
ran := 0\n\
f(a, b) => 'thread ' a '|' b\n\
mylabel:\n\
ran += 1\n\
Loop {\n\
    Sleep(50)\n\
}\n";

/// The script of the thread that looks at the parent it was made by.
const THE_SCRIPT_OF_THE_CHILD: &str = "seen := ''\n\
called := ''\n\
wrote := ''\n\
try seen := A_ParentThread.pzz\n\
catch as e\n\
    seen := 'failed: ' e.Message\n\
try called := A_ParentThread.Call('pf', '1', '2')\n\
catch as e\n\
    called := 'failed: ' e.Message\n\
try {\n\
    A_ParentThread.pzz := 9\n\
    wrote := 'written'\n\
} catch as e {\n\
    wrote := 'failed: ' e.Message\n\
}\n\
Loop {\n\
    Sleep(50)\n\
}\n";

/// A desktop that does nothing and opens nothing: the members of the object
/// of a thread ask it for no window, and the scripts the threads run are
/// the ones above.
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for Fake {
    /// The identity of the thread the desktop was made on.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(the_id_of_this_thread())
    }

    /// The identity of the thread that loaded the script.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        Ok(*THE_MAIN_THREAD_ID.get_or_init(the_id_of_this_thread))
    }

    /// A thread of the AHK_H: a thread of the machine with a desktop of its
    /// own, the way the box starts one.
    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: Arc<TheThread>,
        script: TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        let number = thread.number;
        std::thread::Builder::new()
            .name(format!("ahk-h-thread-{number}"))
            .spawn(move || {
                let mut desktop = Fake;
                ahk::h::threads::live::run_the_thread(&mut desktop, thread, script, dialect);
            })
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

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
impl WindowsRead for Fake {}

impl WindowsChange for Fake {
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// The number of the next thread of the machine the tests see.
static THE_NEXT_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(5000);

/// The identity of the thread that loaded the script of a test.
static THE_MAIN_THREAD_ID: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

/// The identity of the thread of the machine this call runs on.
fn the_id_of_this_thread() -> i64 {
    thread_local! {
        static THE_ID: i64 = THE_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    THE_ID.with(|id| *id)
}

/// Run a script of the dialect, and answer the report of the run.
fn run(source: &str, dialect: &'static dyn Dialect) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script of the test parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(30))
        .with_dialect(dialect)
        .run(&statements)
}

/// The one line the script wrote.
fn the_line(report: &Report) -> String {
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(
        report.output.len(),
        1,
        "the script wrote {:?}",
        report.output
    );
    report.output[0].clone()
}

/// The fields of a line the script wrote as `[field][field]`.
fn the_fields(line: &str) -> Vec<String> {
    line.split(']')
        .filter_map(|part| part.strip_prefix('['))
        .map(|field| field.to_string())
        .collect()
}

/// The text of a script as the literal of a script of the h2: a quote is
/// doubled and a line ends with the mark of a new line of the dialect.
fn the_literal(script: &str) -> String {
    let mut out = String::from("\"");
    for letter in script.chars() {
        match letter {
            '"' => out.push_str("\"\""),
            '\n' => out.push_str("`n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
#[test]
fn threadobj_is_a_name_of_the_h2_alone_and_takes_three_parameters() {
    // Measured: the release of the v1-H refuses `ThreadObj` at the load with
    // "Call to nonexistent function.", and the release of the v2-H refuses a
    // call of four arguments at the load with "Too many parameters passed
    // to function. / Specifically: ThreadObj.Call".
    //
    // The tree refuses the name under the h1 the way the v1-H does. It does
    // **not** refuse a call of four arguments under the h2 at the load: the
    // tree checks no arity of a call of a built-in of the h2 at the load
    // today (`NewThread` with six arguments parses as well), and the refusal
    // of the fork is not carried until that check is carried.
    let source = "t := ThreadObj(\"\")\n";
    let error = match ahk::parse_with(source, ahk::dialect::h1()) {
        Ok(_) => panic!("the h1 parsed the call of ThreadObj"),
        Err(error) => error.message,
    };
    assert!(
        error.contains("Call to nonexistent function."),
        "the reason of the refusal of the h1: {error}"
    );
    // The three parameters of the library load, and the answer is an object.
    let source = format!(
        "t := ThreadObj({script}, \"\", \"The Title\")\n\
         out := IsObject(t) ? 1 : 0\n\
         FileAppend(out, \"*\")\n",
        script = the_literal(THE_SCRIPT_OF_THE_THREAD)
    );
    assert_eq!(the_line(&run(&source, ahk::dialect::h2())), "1");
}

#[test]
fn the_object_of_a_threadobj_reads_and_writes_the_globals_of_the_thread() {
    // Measured: the property syntax reads the globals of the thread, the
    // built-in variables of it included; a name the thread does not have --
    // a global of the caller too -- is refused with "Variable not found.";
    // the write of a global the thread has is seen by the thread, and the
    // write of a name it does not have is refused.
    let source = format!(
        "pzz := 5\n\
         t := ThreadObj({script}, \"\", \"The Title\")\n\
         Sleep(400)\n",
        script = the_literal(THE_SCRIPT_OF_THE_THREAD)
    );
    let source = format!(
        "{source}\
         out := \"[\" t.tzz \"]\"\n\
         out := out \"[\" t.A_AhkVersion \"]\"\n\
         try {{\n\
             out := out \"[\" t.pzz \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         try {{\n\
             out := out \"[\" t.nosuch \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         t.tzz := 9\n\
         out := out \"[\" t.tzz \"]\"\n\
         try {{\n\
             t.pzz := 9\n\
             out := out \"[written]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         FileAppend(out, \"*\")\n"
    );
    let line = the_line(&run(&source, ahk::dialect::h2()));
    let fields = the_fields(&line);
    assert_eq!(fields[0], "5", "the global of the thread: {line}");
    assert!(
        fields[1].starts_with("2.0.") || fields[1].starts_with("1.1."),
        "the built-in variable of the thread: {line}"
    );
    assert!(
        fields[2].starts_with("refused: Variable not found."),
        "a global of the caller is not one of the thread: {line}"
    );
    assert!(
        fields[3].starts_with("refused: Variable not found."),
        "a name the thread does not have: {line}"
    );
    assert_eq!(fields[4], "9", "the global of the thread after the write: {line}");
    assert!(
        fields[5].starts_with("refused: Variable not found."),
        "the write of a name the thread does not have: {line}"
    );
}

#[test]
fn the_calls_of_the_object_of_a_threadobj_answer_what_was_measured() {
    // Measured: `.Call` calls a function of the thread and refuses one that
    // is not there; `.PostCall` is refused at the run and posts nothing;
    // `.FuncPtr` and `.LabelPtr` answer a number and 0 for a name that is
    // not there; `.Exec` answers the empty text and the code ran;
    // `.AddScript` answers a number and the code ran.
    let source = format!(
        "t := ThreadObj({script}, \"\", \"The Title\")\n\
         Sleep(400)\n\
         out := \"[\" t.Call(\"f\", \"1\", \"2\") \"]\"\n\
         try {{\n\
             out := out \"[\" t.Call(\"nofunc\", \"1\") \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         try {{\n\
             out := out \"[\" t.PostCall(\"f\", \"1\", \"2\") \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         out := out \"[\" (IsObject(t.FuncPtr(\"f\")) ? 1 : 0) \"]\"\n\
         out := out \"[\" t.FuncPtr(\"nofunc\") \"]\"\n\
         out := out \"[\" (IsObject(t.LabelPtr(\"mylabel\")) ? 1 : 0) \"]\"\n\
         out := out \"[\" t.LabelPtr(\"nolabel\") \"]\"\n\
         out := out \"[\" t.Exec(\"global yy := 7\") \"]\"\n\
         out := out \"[\" t.yy \"]\"\n\
         out := out \"[\" (t.AddScript(\"global ww := 8\", 1) is Number ? 1 : 0) \"]\"\n\
         out := out \"[\" t.ww \"]\"\n\
         FileAppend(out, \"*\")\n",
        script = the_literal(THE_SCRIPT_OF_THE_THREAD)
    );
    let line = the_line(&run(&source, ahk::dialect::h2()));
    let fields = the_fields(&line);
    assert_eq!(fields[0], "thread 1|2", "the function of the thread: {line}");
    assert!(
        fields[1].starts_with("refused: Variable not found."),
        "a function that is not in the thread: {line}"
    );
    assert!(
        fields[2].contains("refused") && fields[2].contains("SetTimer"),
        "PostCall is refused at the run: {line}"
    );
    assert_eq!(fields[3], "0", "FuncPtr answers a number: {line}");
    assert_eq!(fields[4], "0", "FuncPtr of a name that is not there: {line}");
    assert_eq!(fields[5], "0", "LabelPtr answers a number: {line}");
    assert_eq!(fields[6], "0", "LabelPtr of a name that is not there: {line}");
    assert_eq!(fields[7], "", "Exec answers the empty text: {line}");
    assert_eq!(fields[8], "7", "the code of the Exec ran in the thread: {line}");
    assert_eq!(fields[9], "1", "AddScript answers a number: {line}");
    assert_eq!(fields[10], "8", "the code of the AddScript ran: {line}");
}

#[test]
fn exitapp_of_the_object_ends_the_thread_and_not_the_caller() {
    // Measured: `.ExitApp()` answers the empty text, the caller goes on and
    // the thread ends -- the proxy then answers that the thread is not
    // there any more.
    let source = format!(
        "t := ThreadObj({script}, \"\", \"The Title\")\n\
         Sleep(400)\n\
         out := \"[\" t.ExitApp() \"]\"\n\
         Sleep(600)\n\
         try {{\n\
             out := out \"[\" t.tzz \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         FileAppend(out, \"*\")\n",
        script = the_literal(THE_SCRIPT_OF_THE_THREAD)
    );
    let line = the_line(&run(&source, ahk::dialect::h2()));
    let fields = the_fields(&line);
    assert_eq!(fields[0], "", "ExitApp answers the empty text: {line}");
    assert!(
        fields[1].starts_with("refused:"),
        "the thread ended and the proxy refuses: {line}"
    );
}

#[test]
fn a_thread_reads_and_writes_the_parent_through_a_parent_thread() {
    // Measured: `A_ParentThread` is the proxy of an object of the caller --
    // it reads the globals of the caller, calls the functions of the caller
    // and writes the globals of the caller, and the caller reads what the
    // thread wrote. On the main thread the name is not there.
    let source = format!(
        "pzz := 5\n\
         pf(a, b) => \"parent \" a \"|\" b\n\
         t := ThreadObj({script}, \"\", \"The Title\")\n\
         Sleep(900)\n\
         out := \"[\" t.seen \"]\"\n\
         out := out \"[\" t.called \"]\"\n\
         out := out \"[\" t.wrote \"]\"\n\
         out := out \"[\" pzz \"]\"\n\
         try {{\n\
             out := out \"[\" A_ParentThread \"]\"\n\
         }} catch as e {{\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }}\n\
         FileAppend(out, \"*\")\n",
        script = the_literal(THE_SCRIPT_OF_THE_CHILD)
    );
    let line = the_line(&run(&source, ahk::dialect::h2()));
    let fields = the_fields(&line);
    assert_eq!(fields[0], "5", "the thread read the global of the caller: {line}");
    assert_eq!(fields[1], "parent 1|2", "the thread called a function of the caller: {line}");
    assert_eq!(fields[2], "written", "the thread wrote a global of the caller: {line}");
    assert_eq!(fields[3], "9", "the caller reads what the thread wrote: {line}");
    assert!(
        fields[4].starts_with("refused:"),
        "the main thread has no A_ParentThread: {line}"
    );
}

#[test]
fn objshare_answers_a_number_for_an_object_and_a_proxy_for_the_number() {
    // Measured: `ObjShare(object)` answers an Integer and `ObjShare(that
    // number)` answers a ComObject; through it a property of the object is
    // read and written and a method of it is called.
    let source = "class D6Thing {\n\
         zz := 5\n\
         Call(a, b) => \"called \" a \"|\" b\n\
         Add(n) => this.zz + n\n\
         }\n\
         theThing := D6Thing()\n\
         n := ObjShare(theThing)\n\
         out := \"[\" (IsObject(n) ? 1 : 0) \"]\"\n\
         o := ObjShare(n)\n\
         out := out \"[\" (IsObject(o) ? 1 : 0) \"]\"\n\
         out := out \"[\" o.zz \"]\"\n\
         try {\n\
             out := out \"[\" o.nosuch \"]\"\n\
         } catch as e {\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }\n\
         out := out \"[\" o.Call(\"1\", \"2\") \"]\"\n\
         out := out \"[\" o.Add(3) \"]\"\n\
         o.zz := 9\n\
         out := out \"[\" theThing.zz \"]\"\n\
         try {\n\
             out := out \"[\" ObjShare(\"x\") \"]\"\n\
         } catch as e {\n\
             out := out \"[refused: \" e.Message \"]\"\n\
         }\n\
         FileAppend(out, \"*\")\n";
    let line = the_line(&run(source, ahk::dialect::h2()));
    let fields = the_fields(&line);
    assert_eq!(fields[0], "0", "ObjShare of an object answers a number: {line}");
    assert_eq!(fields[1], "1", "ObjShare of the number answers an object: {line}");
    assert_eq!(fields[2], "5", "the proxy reads a property of the object: {line}");
    assert!(
        fields[3].starts_with("refused:") && fields[3].contains("nosuch"),
        "a property the object does not have: {line}"
    );
    assert_eq!(fields[4], "called 1|2", "the proxy calls a method: {line}");
    assert_eq!(fields[5], "8", "the proxy calls another method: {line}");
    assert_eq!(fields[6], "9", "the write through the proxy is seen by the object: {line}");
    assert!(
        fields[7].starts_with("refused:"),
        "ObjShare of a value that is not an object or a token: {line}"
    );
}

#[test]
fn threadobj_of_an_object_answers_whether_it_is_the_proxy_of_a_thread() {
    // Measured: `ThreadObj(object)` answers 1 when the object is the proxy
    // of a thread and 0 for an object that is not one.
    let source = format!(
        "t := ThreadObj({script}, \"\", \"The Title\")\n\
         Sleep(400)\n\
         out := \"[\" ThreadObj(t) \"]\"\n\
         out := out \"[\" ThreadObj({{}}) \"]\"\n\
         out := out \"[\" ThreadObj(Map()) \"]\"\n\
         FileAppend(out, \"*\")\n",
        script = the_literal(THE_SCRIPT_OF_THE_THREAD)
    );
    assert_eq!(the_line(&run(&source, ahk::dialect::h2())), "[1][0][0]");
}

#[test]
fn a_thread_whose_script_does_not_load_answers_the_empty_text() {
    // Measured: the call of `ThreadObj` whose thread does not load answers
    // the empty text, and not an object.
    let source = "t := ThreadObj(\"#Persistent\", \"\", \"The Title\")\n\
         out := \"[\" (IsObject(t) ? 1 : 0) \"]\"\n\
         out := out \"[\" t \"]\"\n\
         FileAppend(out, \"*\")\n";
    assert_eq!(the_line(&run(source, ahk::dialect::h2())), "[0][]");
}
