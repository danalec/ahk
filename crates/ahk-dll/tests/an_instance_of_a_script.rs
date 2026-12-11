//! An instance of a script and the exports that act on it: what each one
//! answers, and where the crate refuses with the reason instead of dying the
//! way the fork does.
//!
//! Every answer pinned here was measured on the two releases of the fork
//! (`scripts/h8-probes`, 2026-12-06, through the launcher of
//! `scripts/h5-threads-probes`, every run `violations=0`). The probes of the
//! v1-H are `v1-instance`, `v1-post-there`, `v1-post-missing`,
//! `v1-post-few`, `v1-pause-on`, `v1-paused-function`, `v1-two`,
//! `v1-addfile`, `v1-terminate` and `v1-reload`; the traps of the v1-H are
//! `v1-function-eleven`, `v1-exec-broken`, `v1-addscript-broken`,
//! `v1-broken` and `v1-executeline-number`; the traps of the v2-H are
//! `v2-getvar-missing`, `v2-builtin`, `v2-post-there`, `v2-assign-live`,
//! `v2-pause-text`, `v2-pause-int` and `v2-pause-zero`.

use std::time::Duration;

use ahk_dll::exports::{self, ThePauseAsked, TheShape};
use ahk_dll::refusal::the_reason_of_the_last_refusal;
use ahk_dll::threads;

/// The script of the instance: it stays alive, and it has a global, three
/// functions and a label. The label runs once when the script is loaded.
const THE_SCRIPT: &str = "#Persistent\n\
#NoTrayIcon\n\
myvar := \"hello\"\n\
touched := 0\n\
f(a, b) {\n\
    return a \"|\" b\n\
}\n\
k(a, b, c) {\n\
    return a \"/\" b \"/\" c\n\
}\n\
m(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11) {\n\
    return \"eleven\"\n\
}\n\
setit() {\n\
    global posted\n\
    posted := 1\n\
}\n\
mylabel:\n\
    touched += 1\n";

/// The parameters of a call, as the exports carry them.
fn the_parameters(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// A moment for a call that was posted to run in the instance.
fn a_moment() {
    std::thread::sleep(Duration::from_millis(200));
}

#[test]
fn an_instance_answers_the_exports_and_refuses_where_the_fork_dies() {
    let instance = threads::start_an_instance_of_a_text(THE_SCRIPT, "h1", "the test")
        .expect("the instance of the script starts");
    let v1 = TheShape::TheV1;
    let v2 = TheShape::TheV2;

    // The instance is ready, and the label of the script ran once.
    assert!(instance.it_runs(), "the instance runs");
    assert_eq!(exports::ready(Some(&instance)), 1);
    assert_eq!(
        exports::get_var(Some(&instance), v1, "touched", false).as_deref(),
        Some("1")
    );

    // `ahkgetvar`: the contents; the empty text for a name that is not a
    // variable and for a variable that has none.
    assert_eq!(
        exports::get_var(Some(&instance), v1, "myvar", false).as_deref(),
        Some("hello")
    );
    assert_eq!(
        exports::get_var(Some(&instance), v1, "nosuchvar", false).as_deref(),
        Some("")
    );
    assert_eq!(
        exports::get_var(Some(&instance), v1, "1abc", false).as_deref(),
        Some("")
    );
    // A built-in variable is read like any other under the v1-H
    // (`A_AhkVersion` answered `1.1.37.02`).
    assert!(
        exports::get_var(Some(&instance), v1, "A_AhkVersion", false)
            .is_some_and(|text| !text.is_empty()),
        "a built-in variable of the v1-H answers its value"
    );
    // The address of the variable: the tree answers a handle of its own,
    // which the language crate makes, so this round refuses with the reason
    // and answers the empty text.
    assert_eq!(
        exports::get_var(Some(&instance), v1, "myvar", true).as_deref(),
        Some("")
    );
    assert!(
        the_reason_of_the_last_refusal().contains("handle"),
        "the reason of the refusal of the address is there"
    );

    // `ahkassign`: 0 when the value was written, and the instance reads it
    // back; -1 for a built-in variable, which is read-only.
    assert_eq!(exports::assign(Some(&instance), v1, "myvar", "world"), 0);
    assert_eq!(
        exports::get_var(Some(&instance), v1, "myvar", false).as_deref(),
        Some("world")
    );
    assert_eq!(exports::assign(Some(&instance), v1, "A_AhkVersion", "x"), -1);
    // The release of the v1-H answers 0 for a name that is not the name of a
    // variable (`1abc`) and whether it wrote anything was not measured; the
    // tree has no variable of that name to write and refuses with the reason.
    assert_eq!(exports::assign(Some(&instance), v1, "1abc", "x"), -1);
    assert!(
        the_reason_of_the_last_refusal().contains("variable"),
        "the reason of the refusal of the name is there"
    );

    // `ahkFunction`: the text of what the function answered; a parameter
    // that was not given is an empty text, and an empty text that was given
    // is a parameter.
    assert_eq!(
        exports::call(Some(&instance), v1, "f", &the_parameters(&["1", "2"])).as_deref(),
        Some("1|2")
    );
    assert_eq!(
        exports::call(Some(&instance), v1, "k", &the_parameters(&["1"])).as_deref(),
        Some("1//")
    );
    assert_eq!(
        exports::call(Some(&instance), v1, "k", &the_parameters(&["1", "", "3"])).as_deref(),
        Some("1//3")
    );
    // A function that is not there answers the empty text.
    assert_eq!(
        exports::call(Some(&instance), v1, "nosuchfunc", &the_parameters(&["1"])).as_deref(),
        Some("")
    );
    // A function of eleven parameters: the fork shows the error in the
    // thread of the script and the caller never answers. The tree refuses
    // with the reason.
    assert_eq!(
        exports::call(Some(&instance), v1, "m", &the_parameters(&["1"])).as_deref(),
        Some("")
    );
    assert!(
        the_reason_of_the_last_refusal().contains("eleven")
            || the_reason_of_the_last_refusal().contains("ten"),
        "the reason of the refusal of the eleven parameters is there: {}",
        the_reason_of_the_last_refusal()
    );

    // `ahkPostFunction`: 0 once the call was made, and the instance ran it;
    // -1 for a function that is not there.
    assert_eq!(exports::post(Some(&instance), v1, "setit", &[]), 0);
    a_moment();
    assert_eq!(
        exports::get_var(Some(&instance), v1, "posted", false).as_deref(),
        Some("1")
    );
    assert_eq!(
        exports::post(Some(&instance), v1, "nosuchfunc", &the_parameters(&["1"])),
        -1
    );

    // `ahkLabel`: 1 when the label is there -- it runs at once, or it is
    // posted -- and 0 when it is not.
    assert_eq!(exports::label(Some(&instance), v1, "mylabel", false), 1);
    assert_eq!(
        exports::get_var(Some(&instance), v1, "touched", false).as_deref(),
        Some("2")
    );
    assert_eq!(exports::label(Some(&instance), v1, "mylabel", true), 1);
    a_moment();
    assert_eq!(
        exports::get_var(Some(&instance), v1, "touched", false).as_deref(),
        Some("3")
    );
    assert_eq!(exports::label(Some(&instance), v1, "nolabel", false), 0);

    // `ahkExec`: 1 when the lines ran. A text that does not load hangs the
    // caller in the fork; the tree answers 0 and says why.
    assert_eq!(exports::exec(Some(&instance), v1, "yy := 7"), 1);
    assert_eq!(
        exports::get_var(Some(&instance), v1, "yy", false).as_deref(),
        Some("7")
    );
    assert_eq!(exports::exec(Some(&instance), v1, "this is not a line (("), 0);
    assert!(
        the_reason_of_the_last_refusal().contains("load"),
        "the reason of the refusal of the text that does not load is there: {}",
        the_reason_of_the_last_refusal()
    );

    // `addScript`: the handle of the first line that was added, and 0 when
    // the text does not load.
    let added = exports::add_script(Some(&instance), v1, "zz := 5", 1);
    assert!(added > 0, "the handle of the first line added: {added}");
    assert_eq!(
        exports::get_var(Some(&instance), v1, "zz", false).as_deref(),
        Some("5")
    );
    assert_eq!(
        exports::add_script(Some(&instance), v1, "this is not a line ((", 0),
        0
    );
    // `addFile` of a file that is not there hangs the caller in the fork.
    assert_eq!(
        exports::add_file(Some(&instance), v1, "there-is-no-such-file.ahk", 0),
        0
    );
    assert!(
        the_reason_of_the_last_refusal().contains("file"),
        "the reason of the refusal of the file is there: {}",
        the_reason_of_the_last_refusal()
    );

    // `ahkExecuteLine`: the handle of the first line when the pointer is
    // null, and the handle of the next line after one that was given. A
    // number that is not a handle of a line kills the caller in the fork.
    let first = exports::execute_line(Some(&instance), v1, 0, 0, 0);
    assert!(first > 0, "the handle of the first line: {first}");
    let next = exports::execute_line(Some(&instance), v1, first, 0, 0);
    assert!(next > first, "the handle of the next line: {next}");
    assert_eq!(exports::execute_line(Some(&instance), v1, 12345, 1, 1), 0);
    assert!(
        the_reason_of_the_last_refusal().contains("line"),
        "the reason of the refusal of the number is there: {}",
        the_reason_of_the_last_refusal()
    );

    // `ahkPause` of the v1-H: the empty text only reads the state, `1` and
    // `On` pause, and any other text resumes.
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheText(String::new())),
        0
    );
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheText("1".into())),
        1
    );
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheText(String::new())),
        1
    );
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheText("0".into())),
        0
    );
    // The pointer 1 and the pointer 0 of the v1-H pause and resume.
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheNumber(1)),
        1
    );
    assert_eq!(
        exports::pause(Some(&instance), v1, &ThePauseAsked::TheNumber(0)),
        0
    );

    // The exports of the v2-H that die in the caller on a thread that runs:
    // the tree refuses them with the reason.
    assert_eq!(exports::assign(Some(&instance), v2, "myvar", "x"), -1);
    assert!(
        the_reason_of_the_last_refusal().contains("hang"),
        "the reason of the refusal of the assign of the v2-H is there: {}",
        the_reason_of_the_last_refusal()
    );
    assert_eq!(
        exports::pause(Some(&instance), v2, &ThePauseAsked::TheText("1".into())),
        0
    );
    assert!(
        the_reason_of_the_last_refusal().contains("fault"),
        "the reason of the refusal of the pause of the v2-H is there: {}",
        the_reason_of_the_last_refusal()
    );
    assert_eq!(exports::post(Some(&instance), v2, "setit", &[]), -1);
    assert!(
        the_reason_of_the_last_refusal().contains("fault"),
        "the reason of the refusal of the post of the v2-H is there: {}",
        the_reason_of_the_last_refusal()
    );
    assert_eq!(
        exports::get_var(Some(&instance), v2, "nosuchvar", false).as_deref(),
        Some("")
    );
    assert_eq!(
        exports::get_var(Some(&instance), v2, "A_AhkVersion", false).as_deref(),
        Some("")
    );
    // The variable the instance has is read by the v2 shape as well.
    assert_eq!(
        exports::get_var(Some(&instance), v2, "myvar", false).as_deref(),
        Some("world")
    );

    // `ahkReload`: 0, and the script runs again.
    assert_eq!(exports::reload(Some(&instance)), 0);
    a_moment();
    assert_eq!(exports::ready(Some(&instance)), 1);
    assert_eq!(
        exports::get_var(Some(&instance), v1, "myvar", false).as_deref(),
        Some("hello"),
        "the script ran again"
    );

    // `ahkTerminate`: 0, and the instance is not ready any more. The v1-H
    // answers NULL for a text afterwards, and the v2-H the empty text.
    assert_eq!(exports::terminate(Some(&instance), 0), 0);
    assert_eq!(exports::ready(Some(&instance)), 0);
    assert_eq!(exports::get_var(Some(&instance), v1, "myvar", false), None);
    assert_eq!(
        exports::get_var(Some(&instance), v2, "myvar", false).as_deref(),
        Some("")
    );
    assert_eq!(exports::assign(Some(&instance), v1, "myvar", "x"), -1);
    assert_eq!(exports::label(Some(&instance), v1, "mylabel", false), 0);
}
