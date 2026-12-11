//! The table of the threads: the ids the host gets, what an id that names no
//! thread answers, and what a thread that ended answers.
//!
//! The answers were measured on the release of the v2-H
//! (`scripts/h8-probes`, 2026-12-06, through the launcher of
//! `scripts/h5-threads-probes`, every run `violations=0`): the probes
//! `v2-thread`, `v2-two`, `v2-unknown-*` and `v2-ended-*`. An id that names
//! no thread and a thread that ended answer the same: `ahkReady` 0,
//! `ahkgetvar` the empty text, `ahkassign` -1, `ahkExec` 0, `ahkLabel` 0,
//! `ahkPause` 0, `ahkFindFunc`/`ahkFindLabel` 0, `addScript` 0,
//! `ahkExecuteLine` 0 -- and `ahkFunction` and `ahkPostFunction` **fault in
//! the caller**, which the tree refuses with the reason.

use std::time::Duration;

use ahk_dll::exports::{self, ThePauseAsked, TheShape};
use ahk_dll::refusal::the_reason_of_the_last_refusal;
use ahk_dll::threads;

/// The script of a thread of the v2-H: it stays alive, and it has a global,
/// two functions and a label.
const THE_SCRIPT: &str = "Persistent()\n\
myvar := \"hello\"\n\
touched := 0\n\
f(a, b) => a \"|\" b\n\
k(a, b, c) => a \"/\" b \"/\" c\n\
mylabel:\n\
    touched += 1\n";

/// A script that ends at once.
const THE_SCRIPT_THAT_ENDS: &str = "myvar := \"bye\"\n";

/// A moment for a thread to end.
fn a_moment() {
    std::thread::sleep(Duration::from_millis(100));
}

#[test]
fn the_table_names_the_threads_and_answers_for_the_ids_that_name_none() {
    let v2 = TheShape::TheV2;

    // Nothing was started: the id of the process and an id that names no
    // thread are both names of no thread.
    assert!(threads::the_instance_of(threads::THE_ID_OF_THE_PROCESS).is_none());
    assert!(threads::the_instance_of(12345).is_none());
    assert!(threads::the_ids().is_empty());
    assert!(threads::the_last_started().is_none());

    // Two threads: the ids the host gets count from 1, and the id 0 -- the
    // thread of the process that loaded the library -- addresses the first.
    let first = threads::start_an_instance_of_a_text(THE_SCRIPT, "h2", "first")
        .expect("the first thread starts");
    let second = threads::start_an_instance_of_a_text(THE_SCRIPT, "h2", "second")
        .expect("the second thread starts");
    assert_eq!(first.id(), 1);
    assert_eq!(second.id(), 2);
    assert_ne!(first.the_handle(), second.the_handle());
    assert_eq!(threads::the_ids(), vec![1, 2]);
    assert_eq!(
        threads::the_instance_of(threads::THE_ID_OF_THE_PROCESS).map(|thread| thread.id()),
        Some(1)
    );
    assert_eq!(threads::the_instance_of(1).map(|thread| thread.id()), Some(1));
    assert_eq!(threads::the_instance_of(2).map(|thread| thread.id()), Some(2));
    assert!(threads::the_instance_of(3).is_none());
    assert!(threads::the_instance_of(12345).is_none());
    assert_eq!(threads::the_last_started().map(|thread| thread.id()), Some(2));

    // A global of one thread is not seen by the other (measured: `v2-two`).
    assert_eq!(
        exports::get_var(Some(&first), v2, "myvar", false).as_deref(),
        Some("hello")
    );
    assert_eq!(
        exports::get_var(Some(&second), v2, "myvar", false).as_deref(),
        Some("hello")
    );
    // A write of one is not seen by the other either.
    assert_eq!(exports::assign(Some(&first), v2, "myvar", "x"), -1);
    assert_eq!(
        exports::get_var(Some(&first), v2, "myvar", false).as_deref(),
        Some("hello")
    );

    // A thread that ended: the answers of an id that names no thread.
    let ended = threads::start_an_instance_of_a_text(THE_SCRIPT_THAT_ENDS, "h2", "ended")
        .expect("the thread of a script that ends starts");
    let mut waited = 0;
    while ended.it_runs() && waited < 100 {
        a_moment();
        waited += 1;
    }
    assert!(!ended.it_runs(), "the script of the thread ended");
    assert_eq!(exports::ready(Some(&ended)), 0);
    assert_eq!(
        exports::get_var(Some(&ended), v2, "myvar", false).as_deref(),
        Some("")
    );
    assert_eq!(exports::assign(Some(&ended), v2, "myvar", "x"), -1);
    assert_eq!(exports::exec(Some(&ended), v2, "myvar := 1"), 0);
    assert_eq!(exports::label(Some(&ended), v2, "mylabel", false), 0);
    assert_eq!(exports::add_script(Some(&ended), v2, "myvar := 1", 0), 0);
    assert_eq!(exports::execute_line(Some(&ended), v2, 0, 0, 0), 0);
    assert_eq!(
        exports::pause(Some(&ended), v2, &ThePauseAsked::TheText(String::new())),
        0
    );
    // The two that fault in the caller: the tree refuses them with the
    // reason and answers what the export answers when there is nothing.
    assert_eq!(
        exports::call(Some(&ended), v2, "f", &["1".to_string()]).as_deref(),
        Some("")
    );
    assert!(
        the_reason_of_the_last_refusal().contains("fault"),
        "the reason of the refusal of the call is there: {}",
        the_reason_of_the_last_refusal()
    );
    assert_eq!(exports::post(Some(&ended), v2, "f", &["1".to_string()]), -1);

    // The id of a thread that ended still names it: the record stays in the
    // table, and it answers the same as an id that names no thread.
    assert_eq!(
        threads::the_instance_of(ended.id()).map(|thread| thread.id()),
        Some(ended.id())
    );

    // A script that does not load is not a thread of the table: the fork
    // answers the id 0 for it (`v2-broken`), and the tree says why.
    let broken = threads::start_an_instance_of_a_text("this is not a script (((\n", "h2", "broken");
    assert!(broken.is_err(), "a script that does not load is not a thread");
    let reason = broken.unwrap_err();
    assert!(!reason.is_empty(), "the reason of the script that does not load");
}
