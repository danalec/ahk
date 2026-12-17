//! The refusal of the crate: what an export answers when it does what the
//! fork does not, and the reason the host reads after it.
//!
//! The refusal is one for the whole process, so this file is a binary of its
//! own and holds nothing but the test of it. A test of the library that ran
//! beside this one and provoked a refusal of its own would write the same
//! slot, and the empty state that the first assertion of the test pins would
//! then depend on the scheduler: `cargo test --workspace` failed of it on the
//! box and passed on the desktop, which is two schedules and not two
//! machines.

use ahk_dll::refusal::{
    forget_the_last_refusal, refuse, the_last_refusal, the_reason_of_the_last_refusal,
};

/// A process that has not refused answers no refusal, and the reason is the
/// empty text; the last refusal written is the one read back, with the
/// export that refused and the words of the refusal; and forgetting it puts
/// the process back where it was.
#[test]
fn the_reason_of_the_last_refusal_is_the_one_that_was_written() {
    forget_the_last_refusal();
    assert_eq!(the_reason_of_the_last_refusal(), "");
    assert!(the_last_refusal().is_none());
    refuse("ahkgetvar", "the first reason");
    refuse("ahkassign", "the second reason");
    let refusal = the_last_refusal().expect("a refusal was written");
    assert_eq!(refusal.export, "ahkassign");
    assert_eq!(refusal.reason, "the second reason");
    assert_eq!(the_reason_of_the_last_refusal(), "the second reason");
    forget_the_last_refusal();
    assert!(the_last_refusal().is_none());
}
