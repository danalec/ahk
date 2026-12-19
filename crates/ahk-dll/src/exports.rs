//! The exports this tree answers: the C ABI of the two forks, over an
//! instance of a script and the table of the threads.
//!
//! # The two shapes, and why one library carries one of them
//!
//! The v1-H takes no id of a thread -- its exports act on the one instance of
//! the loaded module (`ahkgetvar(name, getVar)`, `ahkFunction(func, p1..p10)`
//! and so on) -- and the v2-H takes the id of the thread last
//! (`DWORD aThreadID = 0`). Both forks name the exports the same way, so one
//! library cannot carry both: **the crate is built with the shape of the
//! v1-H by default, and with the shape of the v2-H under the feature
//! `v2-shape`.** The rules under the shapes are the same functions
//! ([`get_var`], [`assign`], [`call`] and the others), which take the
//! instance they act on and the [`TheShape`] of the fork.
//!
//! # What was measured, and on what
//!
//! Every answer below was measured on the two releases of the fork
//! (`ahkdll-v1-release/x64w/AutoHotkey.dll`, `1.1.37.02`, and
//! `ahkdll-v2-release/x64w/AutoHotkey.dll`, `2.0-beta3-H002`) by
//! `scripts/h8-probes`, which loads the dll of a release in a host and calls
//! its exports on a desktop that is not the interactive one (the launcher of
//! `scripts/h5-threads-probes`); every run answered `violations=0`. The
//! reports are in `scripts/h8-probes/reports`.
//!
//! **The v1-H with no instance** (`v1-nothing`): `ahkReady` 0, `ahkgetvar`
//! **NULL**, `ahkassign` -1, `ahkExec` 0, `ahkFunction` **NULL**,
//! `ahkPostFunction` -1, `ahkLabel` 0, `ahkPause` 0, `addScript` 0, `addFile`
//! 0, `ahkExecuteLine` 0, `ahkIsUnicode` 1.
//!
//! **The v1-H with an instance** (`v1-instance`, `v1-post-there`,
//! `v1-post-missing`, `v1-post-few`, `v1-pause-on`, `v1-paused-function`,
//! `v1-two`, `v1-addfile`, `v1-terminate`, `v1-reload`): `ahkdll` and
//! `ahktextdll` answer the handle of the thread and `ahkReady` is 1 when they
//! answer; `ahkgetvar` answers the contents, the empty text for a name that
//! is not a variable and for a variable that has none, the value of a
//! built-in variable, and with `getVar` the decimal text of an address of
//! the fork; `ahkassign` answers 0 and the instance reads the value back,
//! and -1 for a built-in variable; `ahkFunction` answers the text of what
//! the function answered, a parameter that was not given is an empty text,
//! an empty text that was given is a parameter, and a function that is not
//! there answers the empty text; `ahkPostFunction` answers 0 once the call
//! was made -- the instance ran it -- and -1 for a function that is not
//! there; `ahkLabel` answers 1 when the label is there (it runs at once, or
//! it is posted and runs) and 0 when it is not; `addScript` and `addFile`
//! answer the address of the first line added and the code ran; `ahkExec`
//! answers 1; `ahkExecuteLine` of NULL answers the address of the first line
//! and of a line the address of the next one; `ahkPause` answers the state
//! after the call (`""` and `0` answered 0, `1` answered 1, and the exports
//! still answered on the paused instance); `ahkTerminate` answers 0 and then
//! `ahkReady` is 0 and `ahkgetvar` is NULL; `ahkReload` answers 0 and the
//! script runs again; a second `ahkdll` starts another instance and **the
//! exports act on the last one started**.
//!
//! **Where the v1-H dies** (`v1-function-eleven`, `v1-exec-broken`,
//! `v1-addscript-broken`, `v1-broken`, `v1-executeline-number`):
//! `ahkFunction` of a function of more than the ten parameters of the export
//! shows the error in the thread of the script and the caller never answers;
//! `ahkExec`, `addScript`, `addFile`, `ahkdll` and `ahktextdll` of something
//! that does not load show the error of the load and the caller never
//! answers; `ahkExecuteLine` with a number where the pointer of a line is
//! expected kills the caller (an access violation, and once a stack buffer
//! overrun).
//!
//! **The v2-H** (`v2-thread`, `v2-thread-tail`, `v2-two`, `v2-function-missing`,
//! `v2-post-missing`, `v2-broken`, `v2-nothing-*`, `v2-unknown-*`,
//! `v2-ended-*`): `NewThread` answers the id of the thread of the machine
//! and **0** for a script that does not load; `g_FirstThreadID` is the id of
//! the thread of the *host* and not of the thread that was started; the id 0
//! addresses the state of the module itself. On a thread that runs,
//! `ahkgetvar` answers the contents of a variable of the thread and
//! `ahkFunction`, `ahkLabel`, `ahkFindFunc`, `ahkFindLabel`, `ahkExec`,
//! `addScript` and `ahkExecuteLine` answer as the v1-H does -- and
//! `ahkgetvar` of a name that is not a variable of the thread and of a
//! built-in variable **faults in the caller**, `ahkassign` **hangs the
//! caller**, `ahkPause` **faults for every shape of its first parameter**
//! (the text `1`, the number 1, the number 0) and `ahkPostFunction` of a
//! function that is there **faults**. An id that names no thread and a
//! thread that ended answer the same: `ahkReady` 0, `ahkgetvar` the empty
//! text, `ahkassign` -1, `ahkExec` 0, `ahkLabel` 0, `ahkPause` 0,
//! `addScript` 0, `ahkExecuteLine` 0 -- and `ahkFunction` and
//! `ahkPostFunction` **fault**. With no thread in the table at all, every
//! export of the release faults.
//!
//! # What the crate refuses, and with which reason
//!
//! Where the fork dies, the crate answers what the export answers when there
//! is nothing and keeps the reason ([`crate::refusal`]): the v2 `ahkassign`,
//! `ahkPause` and `ahkPostFunction` of a live thread; the v2 `ahkgetvar` of a
//! name that is not a variable of the thread; the v2 `ahkFunction` and
//! `ahkPostFunction` of an id that names no thread and of a thread that
//! ended; the `ahkFunction` of a function of more than ten parameters; the
//! `ahkExec`, `addScript`, `addFile`, `ahkdll` and `ahktextdll` of something
//! that does not load; the `ahkExecuteLine` of a number that is not the
//! handle of a line this instance answered.
//!
//! Two answers are not the ones of the fork, and the reason says so:
//! `ahkgetvar` with `getVar` -- the tree answers a handle of its own for the
//! address of a variable (the decision D2) and the handle is made inside the
//! language crate, so this round answers the empty text; and `ahkassign` of
//! a name that is not the name of a variable -- the release of the v1-H
//! answers 0 for `1abc` and whether it wrote anything was not measured, and
//! the tree has no variable of that name to write.
//!
//! `ahkFindFunc` and `ahkFindLabel` are **not exported**: they answer the
//! address of a `Func` and of a `Label` of the fork's C++, and the handles
//! the tree answers instead are made inside the language crate.

use std::cell::RefCell;
use std::ffi::{c_int, c_uint};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use ahk::h::threads::live::{THE_WAIT_OF_AN_END, TheScript};
use ahk::runtime::Value;

use crate::instance::{AnInstance, the_text_of_a_value};
use crate::refusal::refuse;
use crate::threads;

/// What `ahkIsUnicode` answers: the tree is Unicode, and the ANSI builds
/// stay out of it (the guardrail of the plan: `AhkIsUnicode` answers 1).
pub const THE_UNICODE: c_int = 1;

/// What `ahkReady` answers while the tree holds no script instance.
pub const NOT_READY: c_int = 0;

/// What `ahkReady` answers when the addressed instance is ready.
pub const READY: c_int = 1;

/// The most parameters a call of `ahkFunction` or of `ahkPostFunction`
/// carries: the ten of the export of the fork.
pub const THE_PARAMETERS_OF_A_CALL: usize = 10;

/// The shape of the exports of a fork: the v1-H takes no id of a thread, and
/// the v2-H takes the id of the thread last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheShape {
    /// The exports of the v1-H: they act on the instance of the module.
    TheV1,
    /// The exports of the v2-H: they act on the thread the id names.
    TheV2,
}

/// What `ahkPause` was asked: the v1-H reads the pointer 1 and the pointer 0
/// as pause and resume, and any other pointer as a text; the v2-H takes a
/// text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThePauseAsked {
    /// The value of the pointer itself.
    TheNumber(i64),
    /// The text the pointer carries.
    TheText(String),
}

/// Whether the text is the name of a variable of a script.
fn is_a_name_of_a_variable(name: &str) -> bool {
    let mut letters = name.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_alphanumeric() || letter == '_')
}

/// Whether the text asks for a pause, the way the v1-H reads it: the first
/// character `1`, or `On` in any casing.
fn the_pause_of_a_text(text: &str) -> bool {
    let mut letters = text.chars();
    match letters.next() {
        Some('1') => true,
        Some('O' | 'o') => matches!(letters.next(), Some('N' | 'n')),
        _ => false,
    }
}

/// The dialect an instance runs: `h1` or `h2`.
fn the_dialect_of(name: &'static str) -> &'static dyn ahk::dialect::Dialect {
    match name {
        "h1" => ahk::dialect::h1(),
        "h2" => ahk::dialect::h2(),
        _ => ahk::dialect::v2(),
    }
}

/// The words of a command line: the words separated by spaces, and a word in
/// quotes keeps its spaces.
pub(crate) fn the_words_of_a_command_line(command_line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut open = false;
    for letter in command_line.chars() {
        match letter {
            '"' => {
                quoted = !quoted;
                open = true;
            }
            _ if quoted => {
                word.push(letter);
                open = true;
            }
            ' ' | '\t' if open => {
                words.push(core::mem::take(&mut word));
                open = false;
            }
            ' ' | '\t' => {}
            _ => {
                word.push(letter);
                open = true;
            }
        }
    }
    if open {
        words.push(word);
    }
    words
}

/// Say why the v2 shape has no thread to act on: with no thread in the table
/// at all the release faults in the caller for every export, and for an id
/// that names no thread it faults for `ahkFunction` and `ahkPostFunction`.
fn the_v2_has_no_thread(export: &'static str, faults_for_an_unknown_id: bool) {
    if threads::the_ids().is_empty() {
        refuse(
            export,
            "no thread was ever started in this process: every export of the release of the v2-H faults in the caller, and the tree answers what the export answers when there is nothing",
        );
    } else if faults_for_an_unknown_id {
        refuse(
            export,
            "the id names no thread of the table: the release of the v2-H faults in the caller for this export, and the tree answers what the export answers when there is nothing",
        );
    }
}

/// What a text export answers when there is nothing: the v1-H answers NULL
/// (measured with no instance, and after `ahkTerminate`), and the v2-H the
/// empty text (measured for an id that names no thread and for a thread that
/// ended).
fn the_text_of_nothing(shape: TheShape) -> Option<String> {
    match shape {
        TheShape::TheV1 => None,
        TheShape::TheV2 => Some(String::new()),
    }
}

/// The answer of `ahkIsUnicode`, for the callers of the crate.
pub fn is_unicode() -> c_int {
    THE_UNICODE
}

/// Whether the tree is Unicode: the constant the export answers.
pub fn the_tree_is_unicode() -> bool {
    THE_UNICODE == 1
}

/// The answer of `ahkReady`: 1 when the addressed instance is ready to
/// execute, 0 when there is none or it is not.
pub fn ready(instance: Option<&AnInstance>) -> c_int {
    match instance {
        Some(instance) if instance.is_ready() => READY,
        _ => NOT_READY,
    }
}

/// What a text export answers when it refuses on an instance that is ready:
/// the v1-H answers a text for an instance and NULL when there is none, and
/// the v2-H answers a text.
fn the_text_of_a_refusal(instance: Option<&AnInstance>, shape: TheShape) -> Option<String> {
    match (shape, instance) {
        (TheShape::TheV1, Some(instance)) if instance.it_runs() => Some(String::new()),
        (TheShape::TheV1, _) => None,
        (TheShape::TheV2, _) => Some(String::new()),
    }
}

/// The answer of `ahkgetvar`: the contents of the variable as text, and
/// nothing (NULL) when the v1 shape has no instance that is ready.
pub fn get_var(
    instance: Option<&AnInstance>,
    shape: TheShape,
    name: &str,
    get_var: bool,
) -> Option<String> {
    if get_var {
        // The fork answers the decimal text of the address of its `Var`. The
        // tree answers a handle of its own (the decision D2), and the handle
        // is made inside the language crate.
        refuse(
            "ahkgetvar",
            "the address of the variable is refused: the tree answers a handle of its own for it (the decision D2), and the handle is made inside the language crate",
        );
        return the_text_of_a_refusal(instance, shape);
    }
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkgetvar", false);
        }
        return the_text_of_nothing(shape);
    };
    if !instance.it_runs() {
        return the_text_of_nothing(shape);
    }
    match shape {
        TheShape::TheV1 => {
            // Measured: a name that is not the name of a variable answers
            // the empty text, and a built-in variable is read like any
            // other -- only its pointer is refused.
            if !is_a_name_of_a_variable(name) {
                return Some(String::new());
            }
            match instance.get_var(name) {
                Some(Ok(value)) => Some(the_text_of_a_value(&value)),
                Some(Err(reason)) => {
                    refuse("ahkgetvar", reason);
                    Some(String::new())
                }
                None => {
                    refuse(
                        "ahkgetvar",
                        "the instance did not answer the read of the variable in time: it does not reach a point of interruption",
                    );
                    Some(String::new())
                }
            }
        }
        TheShape::TheV2 => {
            // Measured: the release faults in the caller for a name that is
            // not a variable of the thread and for a built-in variable.
            if !is_a_name_of_a_variable(name) || ahk::variables::is_built_in(name) {
                refuse(
                    "ahkgetvar",
                    "the name is not a variable of the thread: the release of the v2-H faults in the caller for it, and the tree answers the empty text",
                );
                return Some(String::new());
            }
            match instance.read_a_global_of_the_script(name) {
                Some(Ok(value)) => Some(the_text_of_a_value(&value)),
                Some(Err(reason)) => {
                    refuse(
                        "ahkgetvar",
                        format!("{reason}: the release of the v2-H faults in the caller for a name that is not a variable of the thread, and the tree answers the empty text"),
                    );
                    Some(String::new())
                }
                None => {
                    refuse(
                        "ahkgetvar",
                        "the instance did not answer the read of the variable in time: it does not reach a point of interruption",
                    );
                    Some(String::new())
                }
            }
        }
    }
}

/// The answer of `ahkassign`: 0 when the value was written and -1 when it
/// was not.
pub fn assign(
    instance: Option<&AnInstance>,
    shape: TheShape,
    name: &str,
    value: &str,
) -> c_int {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkassign", false);
        }
        return -1;
    };
    if !instance.it_runs() {
        return -1;
    }
    match shape {
        // Measured: `ahkassign` into a thread that runs hangs the caller.
        TheShape::TheV2 => {
            refuse(
                "ahkassign",
                "the assign into a thread that runs is refused: the release of the v2-H hangs the caller for it, and the tree answers what the export answers when there is nothing",
            );
            -1
        }
        TheShape::TheV1 => {
            if !is_a_name_of_a_variable(name) {
                refuse(
                    "ahkassign",
                    "the name is not the name of a variable: the release of the v1-H answers 0 for it and whether it wrote anything was not measured, and the tree has no variable of that name to write",
                );
                return -1;
            }
            // Measured: -1 for a built-in variable, which is read-only.
            if ahk::variables::is_built_in(name) {
                return -1;
            }
            match instance.write_a_global_of_the_script(name, value) {
                Some(Ok(_)) => 0,
                Some(Err(reason)) => {
                    refuse(
                        "ahkassign",
                        format!("{reason}: the fork adds the variable it is given and the tree refuses the write of a name the script does not have"),
                    );
                    -1
                }
                None => {
                    refuse(
                        "ahkassign",
                        "the instance did not answer the write in time: it does not reach a point of interruption",
                    );
                    -1
                }
            }
        }
    }
}

/// The parameters a call carries. The defaults of the fork are the empty
/// text, so a trailing empty text is a parameter the host did not give; an
/// empty text that another parameter follows was given, and it stays
/// (measured on the release of the v1-H: `ahkFunction("k","1","","3")` on
/// `k(a, b, c)` answered `1//3`).
fn the_parameters_of_a_call(params: &[String]) -> Vec<String> {
    let mut out = params.to_vec();
    while out.last().is_some_and(|param| param.is_empty()) {
        out.pop();
    }
    out
}

/// The values a call of `ahkFunction` or of `ahkPostFunction` carries: the
/// texts of the parameters.
fn the_values_of_a_call(params: &[String]) -> Vec<Value> {
    the_parameters_of_a_call(params)
        .iter()
        .map(|param| Value::Text(param.clone().into()))
        .collect()
}

/// The answer of `ahkFunction`: the text of what the function answered, the
/// empty text when the function is not there, and nothing (NULL) when the v1
/// shape has no instance that is ready.
pub fn call(
    instance: Option<&AnInstance>,
    shape: TheShape,
    name: &str,
    params: &[String],
) -> Option<String> {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkFunction", true);
        }
        return the_text_of_nothing(shape);
    };
    if !instance.it_runs() {
        if shape == TheShape::TheV2 {
            refuse(
                "ahkFunction",
                "the thread ended: the release of the v2-H faults in the caller for ahkFunction of a thread that ended, and the tree answers what the export answers when there is nothing",
            );
        }
        return the_text_of_nothing(shape);
    }
    // Measured: a function of more than the ten parameters of the export is
    // not called -- the release shows the error in the thread of the script
    // and the caller never answers.
    if instance
        .the_required_parameters_of(name)
        .is_some_and(|required| required > THE_PARAMETERS_OF_A_CALL)
    {
        refuse(
            "ahkFunction",
            "the function requires more than the ten parameters of the export: the release of the v1-H shows the error in the thread of the script and the caller never answers, and the tree answers the empty text",
        );
        return Some(String::new());
    }
    match instance.call(name, the_values_of_a_call(params)) {
        Some(Ok(value)) => Some(the_text_of_a_value(&value)),
        // The function is not there: the fork answers the empty text.
        Some(Err(reason)) if reason.is_empty() => Some(String::new()),
        Some(Err(reason)) => {
            refuse("ahkFunction", reason);
            Some(String::new())
        }
        None => {
            refuse(
                "ahkFunction",
                "the instance did not answer the call in time: it does not reach a point of interruption",
            );
            Some(String::new())
        }
    }
}

/// The answer of `ahkPostFunction`: 0 once the call was made and -1 when it
/// was not.
pub fn post(
    instance: Option<&AnInstance>,
    shape: TheShape,
    name: &str,
    params: &[String],
) -> c_int {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkPostFunction", true);
        }
        return -1;
    };
    if !instance.it_runs() {
        if shape == TheShape::TheV2 {
            refuse(
                "ahkPostFunction",
                "the thread ended: the release of the v2-H faults in the caller for ahkPostFunction of a thread that ended, and the tree answers what the export answers when there is nothing",
            );
        }
        return -1;
    }
    // Measured on both releases: -1 for a function that is not there.
    if instance.the_required_parameters_of(name).is_none() {
        return -1;
    }
    match shape {
        // Measured: the release faults in the caller when it posts the call
        // of a function that is there.
        TheShape::TheV2 => {
            refuse(
                "ahkPostFunction",
                "the post of the call of a function that is there is refused: the release of the v2-H faults in the caller for it, and the tree answers what the export answers when there is nothing",
            );
            -1
        }
        // Measured: 0 once the call was made, and the instance ran it; the
        // release answers 0 as well when the parameters are too few.
        TheShape::TheV1 => {
            instance.post(name, the_values_of_a_call(params));
            0
        }
    }
}

/// The answer of `ahkExec`: 1 when the lines ran and 0 when they did not.
pub fn exec(instance: Option<&AnInstance>, shape: TheShape, code: &str) -> c_int {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkExec", false);
        }
        return 0;
    };
    if !instance.it_runs() {
        return 0;
    }
    // Measured: a text that does not load shows the error of the load and
    // the caller never answers.
    if ahk::parser::parse_with(code, the_dialect_of(instance.the_dialect())).is_err() {
        refuse(
            "ahkExec",
            "the text does not load: the release shows the error of the load and the caller never answers, and the tree answers 0",
        );
        return 0;
    }
    match instance.exec(code) {
        Some(Ok(Value::Int(answer))) => answer as c_int,
        Some(Ok(_)) => 0,
        Some(Err(reason)) => {
            refuse("ahkExec", reason);
            0
        }
        None => {
            refuse(
                "ahkExec",
                "the instance did not answer in time: it does not reach a point of interruption",
            );
            0
        }
    }
}

/// The answer of `addScript`: the handle of the first line that was added,
/// and 0 when the text does not load.
pub fn add_script(
    instance: Option<&AnInstance>,
    shape: TheShape,
    code: &str,
    wait: i64,
) -> usize {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("addScript", false);
        }
        return 0;
    };
    if !instance.it_runs() {
        return 0;
    }
    // Measured: a text that does not load shows the error of the load and
    // the caller never answers.
    if ahk::parser::parse_with(code, the_dialect_of(instance.the_dialect())).is_err() {
        refuse(
            "addScript",
            "the text does not load: the release shows the error of the load and the caller never answers, and the tree answers 0",
        );
        return 0;
    }
    match instance.add_script(code, wait) {
        Some(Ok(Value::Int(handle))) if handle > 0 => {
            instance.remember_a_line(handle);
            handle as usize
        }
        Some(Ok(_)) => 0,
        Some(Err(reason)) => {
            refuse("addScript", reason);
            0
        }
        None => {
            refuse(
                "addScript",
                "the instance did not answer in time: it does not reach a point of interruption",
            );
            0
        }
    }
}

/// The answer of `addFile`: the handle of the first line that was added, and
/// 0 when the file is not read or does not load.
pub fn add_file(
    instance: Option<&AnInstance>,
    shape: TheShape,
    path: &str,
    wait: i64,
) -> usize {
    // Measured: a file that is not there shows the error of the load and the
    // caller never answers.
    let Ok(text) = std::fs::read_to_string(path) else {
        refuse(
            "addFile",
            format!("the file {path} is not read: the release shows the error of the load and the caller never answers, and the tree answers 0"),
        );
        return 0;
    };
    add_script(instance, shape, &text, wait)
}

/// The answer of `ahkExecuteLine`: the handle of the first line when the
/// pointer is null, the handle of the line after the one that was given, and
/// 0 when there is no such line.
pub fn execute_line(
    instance: Option<&AnInstance>,
    shape: TheShape,
    line: usize,
    mode: u32,
    wait: u32,
) -> usize {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkExecuteLine", false);
        }
        return 0;
    };
    if !instance.it_runs() {
        return 0;
    }
    // Measured: a number where the pointer of a line is expected kills the
    // caller. The tree answers handles of lines of its own, and a number
    // that is not one this instance answered is refused.
    if line != 0 && !instance.a_line_was_answered(line as i64) {
        refuse(
            "ahkExecuteLine",
            "the number is not the handle of a line this instance answered: the release of the v1-H reads it as the pointer of a line and the caller dies of an access violation, and the tree answers 0",
        );
        return 0;
    }
    match instance.execute_line(line as i64, mode as i64, wait as i64) {
        Some(Ok(Value::Int(handle))) if handle > 0 => {
            instance.remember_a_line(handle);
            handle as usize
        }
        Some(Ok(_)) => 0,
        Some(Err(reason)) => {
            refuse("ahkExecuteLine", reason);
            0
        }
        None => {
            refuse(
                "ahkExecuteLine",
                "the instance did not answer in time: it does not reach a point of interruption",
            );
            0
        }
    }
}

/// The answer of `ahkLabel`: 1 when the label is there -- it runs at once,
/// or it is posted -- and 0 when it is not.
pub fn label(
    instance: Option<&AnInstance>,
    shape: TheShape,
    name: &str,
    nowait: bool,
) -> c_int {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkLabel", false);
        }
        return 0;
    };
    if !instance.it_runs() {
        return 0;
    }
    match instance.label(name, nowait) {
        Some(Ok(Value::Int(answer))) => answer as c_int,
        Some(Ok(_)) => 0,
        Some(Err(reason)) => {
            refuse("ahkLabel", reason);
            0
        }
        None => {
            refuse(
                "ahkLabel",
                "the instance did not answer in time: it does not reach a point of interruption",
            );
            0
        }
    }
}

/// The answer of `ahkPause`: the state after the call, 1 when the script is
/// paused and 0 when it is not.
pub fn pause(
    instance: Option<&AnInstance>,
    shape: TheShape,
    asked: &ThePauseAsked,
) -> c_int {
    let Some(instance) = instance else {
        if shape == TheShape::TheV2 {
            the_v2_has_no_thread("ahkPause", false);
        }
        return 0;
    };
    if !instance.it_runs() {
        return 0;
    }
    match shape {
        // Measured: the release faults in the caller for every shape of the
        // first parameter (the text `1`, the number 1, the number 0).
        TheShape::TheV2 => {
            refuse(
                "ahkPause",
                "the pause of a thread that runs is refused: the release of the v2-H faults in the caller for every shape of the first parameter of ahkPause, and the tree answers what the export answers when there is nothing",
            );
            0
        }
        TheShape::TheV1 => {
            let paused = instance.is_paused();
            let wanted = match asked {
                ThePauseAsked::TheNumber(1) => Some(true),
                ThePauseAsked::TheNumber(0) => Some(false),
                // A pointer that is neither 1 nor 0 is read as a text, and
                // the text of an address is not a name of a variable: it
                // resumes, the way any other text does.
                ThePauseAsked::TheNumber(_) => Some(false),
                // The empty text only reads the state.
                ThePauseAsked::TheText(text) if text.is_empty() => None,
                ThePauseAsked::TheText(text) => Some(the_pause_of_a_text(text)),
            };
            if let Some(wanted) = wanted
                && wanted != paused
            {
                instance.set_paused(wanted);
            }
            c_int::from(instance.is_paused())
        }
    }
}

/// The answer of `ahkTerminate`: 0. The instance is asked to end, and the
/// tree waits for its thread for a bounded time -- the fork waits for ever
/// when the timeout is 0, and the tree never does.
pub fn terminate(instance: Option<&AnInstance>, timeout: i32) -> c_int {
    let Some(instance) = instance else {
        return 0;
    };
    // A terminate wins over a reload that was asked for and is not served
    // yet: the run that takes the reload clears the ask to stop.
    instance.ask_for_no_reload();
    instance.ask_it_to_stop();
    let millis = if timeout < 0 {
        u64::from(timeout.unsigned_abs()).min(THE_WAIT_OF_AN_END)
    } else {
        THE_WAIT_OF_AN_END
    };
    if !instance.wait_for_the_end(millis) {
        refuse(
            "ahkTerminate",
            "the thread of the instance did not end in the time the tree waits for it: the release waits for ever when the timeout is 0, and the tree never waits for ever",
        );
    }
    0
}

/// The answer of `ahkReload`: 0. The instance is asked to run its script
/// again, and it does at its next point of interruption.
pub fn reload(instance: Option<&AnInstance>) -> c_int {
    let Some(instance) = instance else {
        return 0;
    };
    instance.ask_for_the_script_to_run_again();
    0
}

// ---- the C ABI --------------------------------------------------------------

/// Guard a C ABI boundary against unwinding Rust panics.
fn abi_guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

std::thread_local! {
    /// Thread-local buffer of the last text an export answered: stays valid on
    /// this thread until the next text answer on the same thread.
    static THE_LAST_TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    /// Dedicated thread-local buffer for `ahkLastReason()` so reading the refusal
    /// does not overwrite the buffer of a prior `ahkgetvar`/`ahkFunction` answer.
    static THE_LAST_REASON_TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// The most units a text argument may hold before the export refuses it.
const THE_UNITS_OF_A_TEXT: usize = 1 << 20;

fn write_tls_text(slot: &'static std::thread::LocalKey<RefCell<Vec<u16>>>, text: &str) -> *mut u16 {
    slot.with(|cell| {
        let mut buffer = cell.borrow_mut();
        buffer.clear();
        buffer.extend(text.encode_utf16());
        buffer.push(0);
        buffer.as_mut_ptr()
    })
}

/// The pointer of a text an export answers.
fn the_pointer_of_a_text(text: &str) -> *mut u16 {
    write_tls_text(&THE_LAST_TEXT, text)
}

/// The pointer of the text an export answers, and null when it answers
/// nothing.
fn the_pointer_of_an_answer(answer: Option<String>) -> *mut u16 {
    match answer {
        None => std::ptr::null_mut(),
        Some(text) => the_pointer_of_a_text(&text),
    }
}

/// Result of decoding a NUL-terminated UTF-16 C ABI pointer argument.
pub(crate) enum WideArg {
    Null,
    Text(String),
    TooLong,
}

/// Read a NUL-terminated UTF-16 argument safely regardless of 2-byte alignment
/// and bounded by `limit` code units.
///
/// # Safety
///
/// `pointer` must be null or point to a valid NUL-terminated UTF-16 string.
pub(crate) unsafe fn read_wide_arg(
    export: &'static str,
    pointer: *const u16,
    limit: usize,
) -> WideArg {
    if pointer.is_null() {
        return WideArg::Null;
    }
    let aligned = (pointer as usize).is_multiple_of(std::mem::align_of::<u16>());
    let mut unaligned_units = Vec::new();
    let mut at = 0usize;
    loop {
        if at >= limit {
            refuse(
                export,
                "the text is longer than the most an export of the crate reads, and it is refused",
            );
            return WideArg::TooLong;
        }
        // SAFETY: caller keeps the NUL-terminated text alive for the duration of
        // the FFI call; unaligned pointers are read via `read_unaligned`.
        let unit = if aligned {
            unsafe { *pointer.add(at) }
        } else {
            unsafe { pointer.add(at).read_unaligned() }
        };
        if unit == 0 {
            break;
        }
        if !aligned {
            unaligned_units.push(unit);
        }
        at += 1;
    }
    let text = if aligned {
        // SAFETY: `pointer` is aligned and points to `at` valid `u16` units before NUL.
        let units = unsafe { std::slice::from_raw_parts(pointer, at) };
        String::from_utf16_lossy(units)
    } else {
        String::from_utf16_lossy(&unaligned_units)
    };
    WideArg::Text(text)
}

/// The text an argument carries, distinguishing `NULL` from an oversized
/// string (`WideArg::TooLong`).
///
/// # Safety
///
/// The pointer must be null or point at units of two bytes that end with a
/// terminator, as the `LPTSTR` of a build of Unicode is.
unsafe fn the_text_of_an_argument(export: &'static str, pointer: *const u16) -> WideArg {
    // SAFETY: delegated with crate's text length cap.
    unsafe { read_wide_arg(export, pointer, THE_UNITS_OF_A_TEXT) }
}

/// The ten parameters of a call, as the exports carry them: a parameter that
/// is null is the empty text, while an oversized parameter refuses the call (`None`).
unsafe fn the_parameters_of_an_argument(
    export: &'static str,
    pointers: &[*const u16; THE_PARAMETERS_OF_A_CALL],
) -> Option<Vec<String>> {
    let mut params = Vec::with_capacity(THE_PARAMETERS_OF_A_CALL);
    for pointer in pointers {
        // SAFETY: the caller keeps the texts alive for the length of the
        // call.
        match unsafe { the_text_of_an_argument(export, *pointer) } {
            WideArg::Null => params.push(String::new()),
            WideArg::Text(text) => params.push(text),
            WideArg::TooLong => return None,
        }
    }
    Some(params)
}

/// The instance an export of the v1-H acts on: the last one the host started
/// (measured: a second `ahkdll` starts another instance and the exports act
/// on the last one started).
#[cfg(not(feature = "v2-shape"))]
fn the_instance_of_the_v1() -> Option<Arc<AnInstance>> {
    threads::the_last_started()
}

/// The instance an id of the v2-H names.
#[cfg(feature = "v2-shape")]
fn the_instance_of_the_v2(id: u32) -> Option<Arc<AnInstance>> {
    threads::the_instance_of(id)
}

/// The script of an instance the host starts with `ahkdll` or `ahktextdll`:
/// the file or the text, and the words of `args` as its parameters. The
/// `argv` of the fork is not carried: it is the text the fork assigns to
/// `A_ScriptOptions`, which the tree does not have.
#[cfg(not(feature = "v2-shape"))]
fn the_script_of_the_v1(
    file_name: WideArg,
    args: WideArg,
    is_file: bool,
    title: &str,
) -> Option<TheScript> {
    let WideArg::Text(text) = file_name else {
        return None;
    };
    let arg_text = match args {
        WideArg::Null => String::new(),
        WideArg::Text(s) => s,
        WideArg::TooLong => return None,
    };
    Some(TheScript {
        text,
        is_file,
        args: the_words_of_a_command_line(&arg_text),
        title: title.to_string(),
    })
}

/// Start an instance the way `ahkdll` and `ahktextdll` do, and answer the
/// handle of its thread: 0 when it did not start, with the reason.
#[cfg(not(feature = "v2-shape"))]
fn the_handle_of_an_instance(export: &'static str, script: Option<TheScript>) -> usize {
    let Some(script) = script else {
        refuse(export, "the name of the script is not a text");
        return 0;
    };
    let title = script.title.clone();
    match threads::start_an_instance(script, "h1", &title) {
        Ok(instance) => instance.the_handle() as usize,
        Err(reason) => {
            refuse(
                export,
                format!("{reason}: the release of the v1-H shows the error of the load and the caller never answers, and the tree answers 0"),
            );
            0
        }
    }
}

/// The exports of the shape of the v1-H: no id of a thread, and the casings
/// the linker pragmas of `exports.h` write for every function.
#[cfg(not(feature = "v2-shape"))]
mod the_shape_of_the_v1 {
    use super::*;

    /// One casing of a function that reads no memory of the caller.
    macro_rules! the_one_casing {
        ($name:ident, $target:ident, $ret:ty, ($($argument:ident: $kind:ty),*)) => {
            #[unsafe(no_mangle)]
            #[allow(clippy::too_many_arguments)]
            pub extern "C" fn $name($($argument: $kind),*) -> $ret {
                $target($($argument),*)
            }
        };
    }

    /// One casing of a function that reads the texts of its arguments.
    macro_rules! the_one_unsafe_casing {
        ($name:ident, $target:ident, $ret:ty, ($($argument:ident: $kind:ty),*)) => {
            /// Another casing of the export, for a host that binds it under
            /// this name.
            ///
            /// # Safety
            ///
            /// The pointers must be null or wide texts that end with a
            /// terminator, as the export they name asks.
            #[unsafe(no_mangle)]
            #[allow(clippy::too_many_arguments)]
            pub unsafe extern "C" fn $name($($argument: $kind),*) -> $ret {
                // SAFETY: the casing is called with the arguments the caller
                // gave it, and the target is the export it forwards to.
                unsafe { $target($($argument),*) }
            }
        };
    }

    /// The casings of a function that reads no memory of the caller: every
    /// name of the export table of the v1-H that names it, the name of the
    /// function itself excepted. The arguments travel as one group, so that
    /// they are not repeated with the names.
    macro_rules! the_casings {
        ($target:ident, $ret:ty, $arguments:tt, [$($name:ident),+ $(,)?]) => {
            $( the_one_casing!($name, $target, $ret, $arguments); )+
        };
    }

    /// The casings of a function that reads the texts of its arguments.
    macro_rules! the_unsafe_casings {
        ($target:ident, $ret:ty, $arguments:tt, [$($name:ident),+ $(,)?]) => {
            $( the_one_unsafe_casing!($name, $target, $ret, $arguments); )+
        };
    }

    /// The export `ahkIsUnicode` of the v1-H: `int ahkIsUnicode(void)`.
    ///
    /// # Safety
    ///
    /// The export takes no argument and touches no memory.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkIsUnicode() -> c_int {
        THE_UNICODE
    }

    the_casings!(ahkIsUnicode, c_int, (), [AHKISUNICODE, AhkIsUnicode, AhkIsunicode, AhkisUnicode, Ahkisunicode, ahkIsunicode, ahkisUnicode, ahkisunicode]);

    /// The export `ahkReady` of the v1-H: `int ahkReady(void)`.
    ///
    /// # Safety
    ///
    /// The export takes no argument and touches no memory of the caller.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkReady() -> c_int {
        abi_guard(0, || ready(the_instance_of_the_v1().as_deref()))
    }

    the_casings!(ahkReady, c_int, (), [AHKREADY, AhkReady, Ahkready, ahkready]);

    /// The export `ahkdll` of the dll of the v1-H:
    /// `UINT_PTR ahkdll(LPTSTR fileName, LPTSTR argv, LPTSTR args)`.
    ///
    /// # Safety
    ///
    /// The three pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkdll(
        file_name: *const u16,
        argv: *const u16,
        args: *const u16,
    ) -> usize {
        abi_guard(0, || {
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let (file, arguments) = unsafe {
                (
                    the_text_of_an_argument("ahkdll", file_name),
                    the_text_of_an_argument("ahkdll", args),
                )
            };
            let _ = argv;
            the_handle_of_an_instance("ahkdll", the_script_of_the_v1(file, arguments, true, "AutoHotkey"))
        })
    }

    the_unsafe_casings!(ahkdll, usize, (file_name: *const u16, argv: *const u16, args: *const u16), [AHKDLL, AhkDll, Ahkdll, ahkDll]);

    /// The export `ahktextdll` of the dll of the v1-H: the same as `ahkdll`,
    /// over a text instead of a file.
    ///
    /// # Safety
    ///
    /// The three pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahktextdll(
        file_name: *const u16,
        argv: *const u16,
        args: *const u16,
    ) -> usize {
        abi_guard(0, || {
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let (text, arguments) = unsafe {
                (
                    the_text_of_an_argument("ahktextdll", file_name),
                    the_text_of_an_argument("ahktextdll", args),
                )
            };
            let _ = argv;
            the_handle_of_an_instance(
                "ahktextdll",
                the_script_of_the_v1(text, arguments, false, "AutoHotkey"),
            )
        })
    }

    the_unsafe_casings!(ahktextdll, usize, (file_name: *const u16, argv: *const u16, args: *const u16), [AHKTEXTDLL, AhkTextDll, AhkTextdll, AhktextDll, Ahktextdll, ahkTextDll, ahkTextdll, ahktextDll]);

    /// The export `ahkgetvar` of the v1-H:
    /// `LPTSTR ahkgetvar(LPTSTR name, unsigned int getVar = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkgetvar(name: *const u16, ask_the_address: c_uint) -> *mut u16 {
        abi_guard(std::ptr::null_mut(), || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the text alive for the length of the call.
            let answer = match unsafe { the_text_of_an_argument("ahkgetvar", name) } {
                WideArg::Text(name) => get_var(
                    instance.as_deref(),
                    TheShape::TheV1,
                    &name,
                    ask_the_address != 0,
                ),
                WideArg::Null => {
                    refuse("ahkgetvar", "the name of the variable is not a text");
                    None
                }
                WideArg::TooLong => None,
            };
            the_pointer_of_an_answer(answer)
        })
    }

    the_unsafe_casings!(ahkgetvar, *mut u16, (name: *const u16, ask_the_address: c_uint), [AHKGETVAR, AhkGetVar, AhkGetvar, AhkgetVar, Ahkgetvar, ahkGetVar, ahkGetvar, ahkgetVar]);

    /// The export `ahkassign` of the v1-H:
    /// `int ahkassign(LPTSTR name, LPTSTR value)`.
    ///
    /// # Safety
    ///
    /// The two pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkassign(name: *const u16, value: *const u16) -> c_int {
        abi_guard(-1, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let (name, value) = unsafe {
                (
                    the_text_of_an_argument("ahkassign", name),
                    the_text_of_an_argument("ahkassign", value),
                )
            };
            let name = match name {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("ahkassign", "the name of the variable is not a text");
                    return -1;
                }
                WideArg::TooLong => return -1,
            };
            let value = match value {
                WideArg::Text(text) => text,
                WideArg::Null => String::new(),
                WideArg::TooLong => return -1,
            };
            assign(instance.as_deref(), TheShape::TheV1, &name, &value)
        })
    }

    the_unsafe_casings!(ahkassign, c_int, (name: *const u16, value: *const u16), [AHKASSIGN, AhkAssign, Ahkassign, ahkAssign]);

    /// The export `ahkFunction` of the v1-H:
    /// `LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 .. param10)`.
    ///
    /// # Safety
    ///
    /// The eleven pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn ahkFunction(
        func: *const u16,
        param1: *const u16,
        param2: *const u16,
        param3: *const u16,
        param4: *const u16,
        param5: *const u16,
        param6: *const u16,
        param7: *const u16,
        param8: *const u16,
        param9: *const u16,
        param10: *const u16,
    ) -> *mut u16 {
        abi_guard(std::ptr::null_mut(), || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkFunction", func) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("ahkFunction", "the name of the function is not a text");
                    return std::ptr::null_mut();
                }
                WideArg::TooLong => return std::ptr::null_mut(),
            };
            // SAFETY: the same.
            let Some(params) = (unsafe {
                the_parameters_of_an_argument(
                    "ahkFunction",
                    &[
                        param1, param2, param3, param4, param5, param6, param7, param8, param9, param10,
                    ],
                )
            }) else {
                return std::ptr::null_mut();
            };
            the_pointer_of_an_answer(call(instance.as_deref(), TheShape::TheV1, &name, &params))
        })
    }

    the_unsafe_casings!(ahkFunction, *mut u16, (func: *const u16, param1: *const u16, param2: *const u16, param3: *const u16, param4: *const u16, param5: *const u16, param6: *const u16, param7: *const u16, param8: *const u16, param9: *const u16, param10: *const u16), [AHKFUNCTION, AhkFunction, Ahkfunction, ahkfunction]);

    /// The export `ahkPostFunction` of the v1-H:
    /// `int ahkPostFunction(LPTSTR func, LPTSTR param1 .. param10)`.
    ///
    /// # Safety
    ///
    /// The eleven pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn ahkPostFunction(
        func: *const u16,
        param1: *const u16,
        param2: *const u16,
        param3: *const u16,
        param4: *const u16,
        param5: *const u16,
        param6: *const u16,
        param7: *const u16,
        param8: *const u16,
        param9: *const u16,
        param10: *const u16,
    ) -> c_int {
        abi_guard(-1, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkPostFunction", func) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("ahkPostFunction", "the name of the function is not a text");
                    return -1;
                }
                WideArg::TooLong => return -1,
            };
            // SAFETY: the same.
            let Some(params) = (unsafe {
                the_parameters_of_an_argument(
                    "ahkPostFunction",
                    &[
                        param1, param2, param3, param4, param5, param6, param7, param8, param9, param10,
                    ],
                )
            }) else {
                return -1;
            };
            post(instance.as_deref(), TheShape::TheV1, &name, &params)
        })
    }

    the_unsafe_casings!(ahkPostFunction, c_int, (func: *const u16, param1: *const u16, param2: *const u16, param3: *const u16, param4: *const u16, param5: *const u16, param6: *const u16, param7: *const u16, param8: *const u16, param9: *const u16, param10: *const u16), [AHKPOSTFUNCTION, AhkPostFunction, AhkPostfunction, AhkpostFunction, Ahkpostfunction, ahkPostfunction, ahkpostFunction, ahkpostfunction]);

    /// The export `ahkExec` of the v1-H: `int ahkExec(LPTSTR script)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkExec(script: *const u16) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the text alive for the length of the call.
            let code = match unsafe { the_text_of_an_argument("ahkExec", script) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("ahkExec", "the text of the lines is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            exec(instance.as_deref(), TheShape::TheV1, &code)
        })
    }

    the_unsafe_casings!(ahkExec, c_int, (script: *const u16), [AHKEXEC, AhkExec, Ahkexec, ahkexec]);

    /// The export `addScript` of the v1-H:
    /// `UINT_PTR addScript(LPTSTR script, int waitexecute = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn addScript(script: *const u16, wait_execute: c_int) -> usize {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the text alive for the length of the call.
            let code = match unsafe { the_text_of_an_argument("addScript", script) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("addScript", "the text of the lines is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            add_script(
                instance.as_deref(),
                TheShape::TheV1,
                &code,
                wait_execute as i64,
            )
        })
    }

    the_unsafe_casings!(addScript, usize, (script: *const u16, wait_execute: c_int), [ADDSCRIPT, AddScript, Addscript, addscript]);

    /// The export `addFile` of the v1-H:
    /// `UINT_PTR addFile(LPTSTR fileName, int waitexecute = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn addFile(file_name: *const u16, wait_execute: c_int) -> usize {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the text alive for the length of the call.
            let path = match unsafe { the_text_of_an_argument("addFile", file_name) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("addFile", "the name of the file is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            add_file(
                instance.as_deref(),
                TheShape::TheV1,
                &path,
                wait_execute as i64,
            )
        })
    }

    the_unsafe_casings!(addFile, usize, (file_name: *const u16, wait_execute: c_int), [ADDFILE, AddFile, Addfile, addfile]);

    /// The export `ahkExecuteLine` of the v1-H:
    /// `UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait)`.
    ///
    /// # Safety
    ///
    /// The export reads no memory of the caller: `line` is a handle of a
    /// line of the instance, or 0.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkExecuteLine(line: usize, mode: c_uint, wait: c_uint) -> usize {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            execute_line(instance.as_deref(), TheShape::TheV1, line, mode, wait)
        })
    }

    the_casings!(ahkExecuteLine, usize, (line: usize, mode: c_uint, wait: c_uint), [AHKEXECUTELINE, AhkExecuteLine, AhkExecuteline, AhkexecuteLine, Ahkexecuteline, ahkExecuteline, ahkexecuteLine, ahkexecuteline]);

    /// The export `ahkLabel` of the v1-H:
    /// `int ahkLabel(LPTSTR aLabelName, unsigned int nowait = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkLabel(label_name: *const u16, nowait: c_uint) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            // SAFETY: the caller keeps the text alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkLabel", label_name) } {
                WideArg::Text(text) => text,
                WideArg::Null => {
                    refuse("ahkLabel", "the name of the label is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            label(instance.as_deref(), TheShape::TheV1, &name, nowait != 0)
        })
    }

    the_unsafe_casings!(ahkLabel, c_int, (label_name: *const u16, nowait: c_uint), [AHKLABEL, AhkLabel, Ahklabel, ahklabel]);

    /// The export `ahkPause` of the v1-H: `int ahkPause(LPTSTR aChangeTo)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null, the pointer 1, the pointer 0, or a wide text
    /// that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkPause(change_to: *const u16) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v1();
            let asked = match change_to as usize {
                0 | 1 => ThePauseAsked::TheNumber(change_to as i64),
                // SAFETY: the caller keeps the text alive for the length of the
                // call.
                _ => match unsafe { the_text_of_an_argument("ahkPause", change_to) } {
                    WideArg::Text(text) => ThePauseAsked::TheText(text),
                    WideArg::Null => ThePauseAsked::TheNumber(change_to as i64),
                    WideArg::TooLong => {
                        return instance
                            .as_deref()
                            .map_or(0, |inst| c_int::from(inst.it_runs() && inst.is_paused()));
                    }
                },
            };
            pause(instance.as_deref(), TheShape::TheV1, &asked)
        })
    }

    the_unsafe_casings!(ahkPause, c_int, (change_to: *const u16), [AHKPAUSE, AhkPause, Ahkpause, ahkpause]);

    /// The export `ahkReload` of the dll of the v1-H:
    /// `int ahkReload(int timeout = 0)`.
    ///
    /// # Safety
    ///
    /// The export reads no memory of the caller.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkReload(_timeout: c_int) -> c_int {
        abi_guard(0, || reload(the_instance_of_the_v1().as_deref()))
    }

    the_casings!(ahkReload, c_int, (timeout: c_int), [AHKRELOAD, AhkReload, Ahkreload, ahkreload]);

    /// The export `ahkTerminate` of the dll of the v1-H:
    /// `BOOL ahkTerminate(int timeout = 0)`.
    ///
    /// # Safety
    ///
    /// The export reads no memory of the caller.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkTerminate(timeout: c_int) -> c_int {
        abi_guard(0, || terminate(the_instance_of_the_v1().as_deref(), timeout))
    }

    the_casings!(ahkTerminate, c_int, (timeout: c_int), [AHKTERMINATE, AhkTerminate, Ahkterminate, ahkterminate]);
}

#[cfg(not(feature = "v2-shape"))]
pub use the_shape_of_the_v1::*;

/// The exports of the shape of the v2-H: the id of the thread last, and one
/// name for every function.
#[cfg(feature = "v2-shape")]
mod the_shape_of_the_v2 {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// The data export `g_FirstThreadID` of the v2-H: 0 until the first
    /// `NewThread` call, then set to the host thread identifier.
    #[unsafe(no_mangle)]
    #[allow(non_upper_case_globals)]
    pub static g_FirstThreadID: AtomicU32 = AtomicU32::new(0);

    /// Target function pointed to by `g_ThreadExitApp`: terminates the
    /// addressed thread (or thread 0 when `thread_id == 0`).
    pub extern "system" fn thread_exit_app(thread_id: usize) {
        abi_guard((), || {
            let instance = the_instance_of_the_v2(thread_id as u32);
            let _ = terminate(instance.as_deref(), 0);
        });
    }

    /// The data export `g_ThreadExitApp` of the v2-H (`extern FARPROC`).
    #[unsafe(no_mangle)]
    #[allow(non_upper_case_globals)]
    pub static g_ThreadExitApp: extern "system" fn(usize) = thread_exit_app;

    fn host_thread_id() -> u32 {
        // Stable non-zero 32-bit identifier for the calling host thread.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::thread::current().id().hash(&mut h);
        let id = (h.finish() as u32) & 0x7FFF_FFFF;
        if id == 0 { 1 } else { id }
    }

    /// The export `ahkIsUnicode`: the tree is Unicode.
    ///
    /// # Safety
    ///
    /// The export takes no argument and touches no memory.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkIsUnicode() -> c_int {
        THE_UNICODE
    }

    /// The export `NewThread` of the v2-H:
    /// `DWORD NewThread(LPCTSTR aScript, LPCTSTR aCmdLine, LPCTSTR aTitle)`.
    ///
    /// # Safety
    ///
    /// The three pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn NewThread(
        script: *const u16,
        command_line: *const u16,
        title: *const u16,
    ) -> u32 {
        abi_guard(0, || {
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let (text, arguments, title) = unsafe {
                (
                    the_text_of_an_argument("NewThread", script),
                    the_text_of_an_argument("NewThread", command_line),
                    the_text_of_an_argument("NewThread", title),
                )
            };
            let text = match text {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("NewThread", "the text of the script is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            let arguments = match arguments {
                WideArg::Text(t) => t,
                WideArg::Null => String::new(),
                WideArg::TooLong => return 0,
            };
            let title = match title {
                WideArg::Text(t) => t,
                WideArg::Null => "AutoHotkey".to_string(),
                WideArg::TooLong => return 0,
            };
            let script = TheScript {
                text,
                is_file: false,
                args: the_words_of_a_command_line(&arguments),
                title: title.clone(),
            };
            match threads::start_an_instance(script, "h2", &title) {
                Ok(instance) => {
                    let _ = g_FirstThreadID.compare_exchange(
                        0,
                        host_thread_id(),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    );
                    instance.id()
                }
                // Measured: the release answers the id 0 for a script that does
                // not load.
                Err(reason) => {
                    refuse("NewThread", reason);
                    0
                }
            }
        })
    }

    /// The export `ahkReady` of the v2-H: `int ahkReady(DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The export reads no memory of the caller.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkReady(thread_id: u32) -> c_int {
        abi_guard(0, || ready(the_instance_of_the_v2(thread_id).as_deref()))
    }

    /// The export `ahkgetvar` of the v2-H:
    /// `LPTSTR ahkgetvar(LPTSTR name, int getVar = 0, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkgetvar(
        name: *const u16,
        ask_the_address: c_uint,
        thread_id: u32,
    ) -> *mut u16 {
        abi_guard(std::ptr::null_mut(), || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the text alive for the length of the call.
            let answer = match unsafe { the_text_of_an_argument("ahkgetvar", name) } {
                WideArg::Text(name) => get_var(
                    instance.as_deref(),
                    TheShape::TheV2,
                    &name,
                    ask_the_address != 0,
                ),
                WideArg::Null => {
                    refuse("ahkgetvar", "the name of the variable is not a text");
                    Some(String::new())
                }
                WideArg::TooLong => Some(String::new()),
            };
            the_pointer_of_an_answer(answer)
        })
    }

    /// The export `ahkassign` of the v2-H:
    /// `int ahkassign(LPTSTR name, LPTSTR value, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The two pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkassign(name: *const u16, value: *const u16, thread_id: u32) -> c_int {
        abi_guard(-1, || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let (name, value) = unsafe {
                (
                    the_text_of_an_argument("ahkassign", name),
                    the_text_of_an_argument("ahkassign", value),
                )
            };
            let name = match name {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("ahkassign", "the name of the variable is not a text");
                    return -1;
                }
                WideArg::TooLong => return -1,
            };
            let value = match value {
                WideArg::Text(t) => t,
                WideArg::Null => String::new(),
                WideArg::TooLong => return -1,
            };
            assign(instance.as_deref(), TheShape::TheV2, &name, &value)
        })
    }

    /// The export `ahkFunction` of the v2-H:
    /// `LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 .. param10, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The eleven pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn ahkFunction(
        func: *const u16,
        param1: *const u16,
        param2: *const u16,
        param3: *const u16,
        param4: *const u16,
        param5: *const u16,
        param6: *const u16,
        param7: *const u16,
        param8: *const u16,
        param9: *const u16,
        param10: *const u16,
        thread_id: u32,
    ) -> *mut u16 {
        abi_guard(std::ptr::null_mut(), || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkFunction", func) } {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("ahkFunction", "the name of the function is not a text");
                    return the_pointer_of_an_answer(Some(String::new()));
                }
                WideArg::TooLong => return the_pointer_of_an_answer(Some(String::new())),
            };
            // SAFETY: the same.
            let Some(params) = (unsafe {
                the_parameters_of_an_argument(
                    "ahkFunction",
                    &[
                        param1, param2, param3, param4, param5, param6, param7, param8, param9, param10,
                    ],
                )
            }) else {
                return the_pointer_of_an_answer(Some(String::new()));
            };
            the_pointer_of_an_answer(call(instance.as_deref(), TheShape::TheV2, &name, &params))
        })
    }

    /// The export `ahkPostFunction` of the v2-H:
    /// `int ahkPostFunction(LPTSTR func, LPTSTR param1 .. param10, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The eleven pointers must be null or wide texts that end with a
    /// terminator.
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn ahkPostFunction(
        func: *const u16,
        param1: *const u16,
        param2: *const u16,
        param3: *const u16,
        param4: *const u16,
        param5: *const u16,
        param6: *const u16,
        param7: *const u16,
        param8: *const u16,
        param9: *const u16,
        param10: *const u16,
        thread_id: u32,
    ) -> c_int {
        abi_guard(-1, || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the texts alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkPostFunction", func) } {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("ahkPostFunction", "the name of the function is not a text");
                    return -1;
                }
                WideArg::TooLong => return -1,
            };
            // SAFETY: the same.
            let Some(params) = (unsafe {
                the_parameters_of_an_argument(
                    "ahkPostFunction",
                    &[
                        param1, param2, param3, param4, param5, param6, param7, param8, param9, param10,
                    ],
                )
            }) else {
                return -1;
            };
            post(instance.as_deref(), TheShape::TheV2, &name, &params)
        })
    }

    /// The export `ahkExec` of the v2-H:
    /// `int ahkExec(LPTSTR script, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkExec(script: *const u16, thread_id: u32) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the text alive for the length of the call.
            let code = match unsafe { the_text_of_an_argument("ahkExec", script) } {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("ahkExec", "the text of the lines is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            exec(instance.as_deref(), TheShape::TheV2, &code)
        })
    }

    /// The export `addScript` of the v2-H:
    /// `UINT_PTR addScript(LPTSTR script, int waitexecute = 0, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn addScript(script: *const u16, wait_execute: c_int, thread_id: u32) -> usize {
        abi_guard(0, || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the text alive for the length of the call.
            let code = match unsafe { the_text_of_an_argument("addScript", script) } {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("addScript", "the text of the lines is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            add_script(
                instance.as_deref(),
                TheShape::TheV2,
                &code,
                wait_execute as i64,
            )
        })
    }

    /// The export `ahkExecuteLine` of the v2-H:
    /// `UINT_PTR ahkExecuteLine(UINT_PTR line, int aMode, int wait, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The export reads no memory of the caller: `line` is a handle of a
    /// line of the instance, or 0.
    #[unsafe(no_mangle)]
    pub extern "C" fn ahkExecuteLine(
        line: usize,
        mode: c_uint,
        wait: c_uint,
        thread_id: u32,
    ) -> usize {
        abi_guard(0, || {
            let instance = the_instance_of_the_v2(thread_id);
            execute_line(instance.as_deref(), TheShape::TheV2, line, mode, wait)
        })
    }

    /// The export `ahkLabel` of the v2-H:
    /// `int ahkLabel(LPTSTR aLabelName, int nowait = 0, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkLabel(label_name: *const u16, nowait: c_uint, thread_id: u32) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v2(thread_id);
            // SAFETY: the caller keeps the text alive for the length of the call.
            let name = match unsafe { the_text_of_an_argument("ahkLabel", label_name) } {
                WideArg::Text(t) => t,
                WideArg::Null => {
                    refuse("ahkLabel", "the name of the label is not a text");
                    return 0;
                }
                WideArg::TooLong => return 0,
            };
            label(instance.as_deref(), TheShape::TheV2, &name, nowait != 0)
        })
    }

    /// The export `ahkPause` of the v2-H:
    /// `int ahkPause(LPTSTR aChangeTo, DWORD aThreadID = 0)`.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a wide text that ends with a terminator.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ahkPause(change_to: *const u16, thread_id: u32) -> c_int {
        abi_guard(0, || {
            let instance = the_instance_of_the_v2(thread_id);
            let asked = match change_to as usize {
                0 => ThePauseAsked::TheNumber(0),
                1 => ThePauseAsked::TheNumber(1),
                // SAFETY: caller passes either `0`/`1` or a NUL-terminated UTF-16 string pointer.
                _ => match unsafe { the_text_of_an_argument("ahkPause", change_to) } {
                    WideArg::Text(text) => ThePauseAsked::TheText(text),
                    WideArg::Null => ThePauseAsked::TheNumber(change_to as i64),
                    WideArg::TooLong => return 0,
                },
            };
            pause(instance.as_deref(), TheShape::TheV2, &asked)
        })
    }
}

#[cfg(feature = "v2-shape")]
pub use the_shape_of_the_v2::*;

/// The reason of the last refusal of the process, as a text; null when no
/// export refused. **This is not a name of the fork:** it is the one export
/// the crate adds, so that a host across the C ABI can read why an export
/// answered what it answers when there is nothing.
///
/// # Safety
///
/// The export takes no argument and touches no memory of the caller. The
/// pointer it answers stays valid until the next answer of a text.
#[unsafe(no_mangle)]
pub extern "C" fn ahkLastReason() -> *mut u16 {
    abi_guard(std::ptr::null_mut(), || match crate::refusal::the_last_refusal() {
        None => std::ptr::null_mut(),
        Some(refusal) => write_tls_text(&THE_LAST_REASON_TEXT, &refusal.reason),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_is_unicode_and_the_export_answers_it() {
        assert!(the_tree_is_unicode());
        assert_eq!(is_unicode(), 1);
        assert_eq!(ahkIsUnicode(), 1);
    }

    #[test]
    fn nothing_is_ready_while_no_script_instance_is_there() {
        assert_eq!(ready(None), 0);
    }

    #[test]
    fn the_nine_casings_of_the_export_are_the_ones_of_the_fork() {
        // The list is the one of `exports.h` of the v1-H: the name of the
        // function and the seven other spellings its linker pragmas add.
        let casings = [
            "ahkIsUnicode",
            "AHKISUNICODE",
            "AhkIsUnicode",
            "AhkIsunicode",
            "AhkisUnicode",
            "Ahkisunicode",
            "ahkIsunicode",
            "ahkisUnicode",
            "ahkisunicode",
        ];
        assert_eq!(casings.len(), 9);
        assert_eq!(casings[0], "ahkIsUnicode");
        let mut sorted = casings.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 9, "no casing is written twice");
        for casing in casings {
            assert!(
                casing.eq_ignore_ascii_case("ahkisunicode"),
                "{casing} is a casing of the name"
            );
        }
    }

    #[test]
    fn the_pause_of_a_text_is_the_one_of_the_v1() {
        // Read in `exports.cpp` of the v1-H and measured on the release: the
        // first character `1`, or `On` in any casing.
        assert!(the_pause_of_a_text("1"));
        assert!(the_pause_of_a_text("1abc"));
        assert!(the_pause_of_a_text("On"));
        assert!(the_pause_of_a_text("on"));
        assert!(the_pause_of_a_text("ON"));
        assert!(!the_pause_of_a_text("0"));
        assert!(!the_pause_of_a_text("O"));
        assert!(!the_pause_of_a_text("Off"));
        assert!(!the_pause_of_a_text(""));
    }

    #[test]
    fn the_words_of_a_command_line_keep_the_spaces_of_a_quoted_word() {
        assert_eq!(
            the_words_of_a_command_line("one \"two three\" four"),
            vec!["one", "two three", "four"]
        );
        assert_eq!(the_words_of_a_command_line(""), Vec::<String>::new());
    }

    #[test]
    fn a_name_of_a_variable_begins_with_a_letter_or_an_underscore() {
        assert!(is_a_name_of_a_variable("myvar"));
        assert!(is_a_name_of_a_variable("_a"));
        assert!(!is_a_name_of_a_variable("1abc"));
        assert!(!is_a_name_of_a_variable(""));
        assert!(!is_a_name_of_a_variable("a b"));
    }

    #[test]
    fn terminate_min_timeout_and_last_reason_do_not_panic_or_clobber_last_text() {
        assert_eq!(terminate(None, i32::MIN), 0);
        refuse("testExport", "some refusal reason");
        let text_ptr = the_pointer_of_a_text("keep me intact");
        let reason_ptr = ahkLastReason();
        assert!(!reason_ptr.is_null());
        assert_ne!(text_ptr, reason_ptr);
        // Verify the prior `THE_LAST_TEXT` buffer still contains `"keep me intact"`.
        let mut units = Vec::new();
        let mut idx = 0usize;
        loop {
            let unit = unsafe { *text_ptr.add(idx) };
            if unit == 0 {
                break;
            }
            units.push(unit);
            idx += 1;
        }
        assert_eq!(String::from_utf16(&units).unwrap(), "keep me intact");
    }

    #[test]
    fn read_wide_arg_handles_odd_alignment_and_oversized_strings() {
        let wide: Vec<u16> = "hi\0".encode_utf16().collect();
        let mut unaligned = [0u8; 16];
        for (i, unit) in wide.iter().enumerate() {
            unaligned[1 + i * 2..1 + i * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
        let odd_ptr = unsafe { unaligned.as_ptr().add(1) } as *const u16;
        match unsafe { read_wide_arg("test", odd_ptr, THE_UNITS_OF_A_TEXT) } {
            WideArg::Text(s) => assert_eq!(s, "hi"),
            _ => panic!("expected unaligned wide string to decode"),
        }

        let too_long = vec![b'a' as u16; THE_UNITS_OF_A_TEXT + 2];
        assert!(matches!(
            unsafe { read_wide_arg("test", too_long.as_ptr(), THE_UNITS_OF_A_TEXT) },
            WideArg::TooLong
        ));
    }
}
