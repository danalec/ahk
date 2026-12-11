//! The exports of the crate with no instance of a script: what each one
//! answers when the host has started nothing, and what the two shapes answer
//! for a name that names no instance.
//!
//! Every answer pinned here was measured on the two releases of the fork
//! (`scripts/h8-probes`, 2026-12-06, through the launcher of
//! `scripts/h5-threads-probes`, every run `violations=0`):
//!
//! - the v1-H (`v1-nothing`): `ahkReady` 0, `ahkgetvar` **NULL**,
//!   `ahkassign` -1, `ahkExec` 0, `ahkFunction` **NULL**, `ahkPostFunction`
//!   -1, `ahkLabel` 0, `ahkPause` 0, `ahkFindFunc`/`ahkFindLabel` 0,
//!   `addScript`/`addFile` 0, `ahkExecuteLine` 0, `ahkIsUnicode` 1;
//! - the v2-H (`v2-nothing-*`): **every** export faults in the caller with an
//!   access violation when no thread was ever started, so the tree refuses
//!   them with the reason and answers what the export answers when there is
//!   nothing: the empty text for a text, 0 for a number.

use ahk_dll::exports::{self, ThePauseAsked, TheShape};
use ahk_dll::refusal::the_reason_of_the_last_refusal;

/// A wide text with its terminator, the `LPTSTR` of a build of Unicode.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(core::iter::once(0)).collect()
}

/// The text a `LPTSTR` answers, and nothing when the pointer is null.
fn the_text_of(pointer: *const u16) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let mut units = Vec::new();
    let mut at = 0usize;
    loop {
        // SAFETY: the exports of the crate answer a pointer into a buffer
        // they keep until the next answer, and the terminator ends it.
        let unit = unsafe { *pointer.add(at) };
        if unit == 0 {
            break;
        }
        units.push(unit);
        at += 1;
    }
    Some(String::from_utf16_lossy(&units))
}

#[test]
fn the_tree_is_unicode() {
    assert_eq!(exports::is_unicode(), 1);
    assert!(exports::the_tree_is_unicode());
    assert_eq!(exports::ahkIsUnicode(), 1);
}

#[test]
fn the_rules_of_the_v1_answer_what_the_fork_answers_with_no_instance() {
    let shape = TheShape::TheV1;
    assert_eq!(exports::ready(None), 0);
    assert_eq!(exports::get_var(None, shape, "myvar", false), None);
    assert_eq!(exports::get_var(None, shape, "myvar", true), None);
    assert_eq!(exports::assign(None, shape, "myvar", "hello"), -1);
    assert_eq!(exports::exec(None, shape, "zz := 5"), 0);
    assert_eq!(exports::call(None, shape, "f", &["1".to_string()]), None);
    assert_eq!(exports::post(None, shape, "f", &["1".to_string()]), -1);
    assert_eq!(exports::label(None, shape, "mylabel", false), 0);
    assert_eq!(
        exports::pause(None, shape, &ThePauseAsked::TheText(String::new())),
        0
    );
    assert_eq!(exports::add_script(None, shape, "zz := 5", 0), 0);
    assert_eq!(exports::add_file(None, shape, "there-is-no-such-file.ahk", 0), 0);
    assert_eq!(exports::execute_line(None, shape, 0, 0, 0), 0);
    assert_eq!(exports::terminate(None, 0), 0);
    assert_eq!(exports::reload(None), 0);
}

#[test]
fn the_rules_of_the_v2_refuse_with_the_reason_when_no_thread_was_ever_started() {
    let shape = TheShape::TheV2;
    // The release faults in the caller for every one of these: the tree
    // answers what the export answers when there is nothing, and says why.
    assert_eq!(exports::ready(None), 0);
    assert_eq!(exports::get_var(None, shape, "myvar", false), Some(String::new()));
    assert_eq!(exports::assign(None, shape, "myvar", "hello"), -1);
    assert_eq!(exports::exec(None, shape, "zz := 5"), 0);
    assert_eq!(exports::call(None, shape, "f", &["1".to_string()]), Some(String::new()));
    assert_eq!(exports::post(None, shape, "f", &["1".to_string()]), -1);
    assert_eq!(exports::label(None, shape, "mylabel", false), 0);
    assert_eq!(
        exports::pause(None, shape, &ThePauseAsked::TheText(String::new())),
        0
    );
    assert_eq!(exports::add_script(None, shape, "zz := 5", 0), 0);
    assert_eq!(exports::execute_line(None, shape, 0, 0, 0), 0);
    let reason = the_reason_of_the_last_refusal();
    assert!(
        reason.contains("no thread") || reason.contains("names no thread"),
        "the reason of the refusal is there: {reason}"
    );
}

#[cfg(not(feature = "v2-shape"))]
#[test]
fn the_c_exports_of_the_v1_answer_what_the_fork_answers_with_no_instance() {
    assert_eq!(exports::ahkReady(), 0);
    let name = wide("myvar");
    let value = wide("hello");
    // SAFETY: the pointers are wide texts that end with a terminator, and
    // the exports of the crate read nothing else.
    unsafe {
        assert_eq!(the_text_of(exports::ahkgetvar(name.as_ptr(), 0)), None);
        assert_eq!(the_text_of(exports::ahkgetvar(name.as_ptr(), 1)), None);
        assert_eq!(exports::ahkassign(name.as_ptr(), value.as_ptr()), -1);
        let code = wide("zz := 5");
        assert_eq!(exports::ahkExec(code.as_ptr()), 0);
        let function = wide("f");
        let one = wide("1");
        let empty = wide("");
        assert_eq!(
            the_text_of(exports::ahkFunction(
                function.as_ptr(),
                one.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
            )),
            None
        );
        assert_eq!(
            exports::ahkPostFunction(
                function.as_ptr(),
                one.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
            ),
            -1
        );
        let label = wide("mylabel");
        assert_eq!(exports::ahkLabel(label.as_ptr(), 0), 0);
        assert_eq!(exports::ahkPause(empty.as_ptr()), 0);
        assert_eq!(exports::addScript(code.as_ptr(), 0), 0);
        let file = wide("there-is-no-such-file.ahk");
        assert_eq!(exports::addFile(file.as_ptr(), 0), 0);
        assert_eq!(exports::ahkExecuteLine(0, 0, 0), 0);
    }
}

#[cfg(feature = "v2-shape")]
#[test]
fn the_c_exports_of_the_v2_answer_what_the_fork_answers_with_no_thread() {
    assert_eq!(exports::ahkReady(0), 0);
    let name = wide("myvar");
    let value = wide("hello");
    // SAFETY: the pointers are wide texts that end with a terminator, and
    // the exports of the crate read nothing else.
    unsafe {
        assert_eq!(
            the_text_of(exports::ahkgetvar(name.as_ptr(), 0, 0)),
            Some(String::new())
        );
        assert_eq!(exports::ahkassign(name.as_ptr(), value.as_ptr(), 0), -1);
        let code = wide("zz := 5");
        assert_eq!(exports::ahkExec(code.as_ptr(), 0), 0);
        let function = wide("f");
        let one = wide("1");
        let empty = wide("");
        assert_eq!(
            the_text_of(exports::ahkFunction(
                function.as_ptr(),
                one.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                0,
            )),
            Some(String::new())
        );
        assert_eq!(
            exports::ahkPostFunction(
                function.as_ptr(),
                one.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                0,
            ),
            -1
        );
        let label = wide("mylabel");
        assert_eq!(exports::ahkLabel(label.as_ptr(), 0, 0), 0);
        assert_eq!(exports::ahkPause(empty.as_ptr(), 0), 0);
        assert_eq!(exports::addScript(code.as_ptr(), 0, 0), 0);
        assert_eq!(exports::ahkExecuteLine(0, 0, 0, 0), 0);
    }
}
