//! The reason of a refusal: why an export of the crate did not do what the
//! fork does.
//!
//! The two releases of the fork die where the tree must not: a call that
//! hangs the caller, a call that faults in it, a write into a thread that
//! never answers. The crate refuses those with the reason instead, and
//! answers what the export answers when there is nothing. The reason is
//! kept here, where the host reads it -- in Rust with
//! [`the_reason_of_the_last_refusal`], and across the C ABI with the export
//! `ahkLastReason`, which is the one name of the surface that is not a name
//! of the fork.
//!
//! The reason is one for the whole process: the exports may be called from
//! any thread of the host, and the last refusal is the one the host asks
//! about after a call that answered "nothing". The test of it lives in
//! `tests/the_refusal.rs`, a binary of its own: the slot is of the process,
//! so a test of the library that ran beside it and provoked a refusal of its
//! own would write the same slot, and the empty state the test reads would
//! be a race of the scheduler instead of a fact of the crate.

use std::sync::Mutex;

/// A refusal: the export that refused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ARefusal {
    /// The name of the export that refused.
    pub export: &'static str,
    /// Why it refused, in the words of the tree.
    pub reason: String,
}

/// The last refusal of the process.
static THE_LAST_REFUSAL: Mutex<Option<ARefusal>> = Mutex::new(None);

/// Say that an export refused, and why.
pub fn refuse(export: &'static str, reason: impl Into<String>) {
    let refusal = ARefusal {
        export,
        reason: reason.into(),
    };
    *THE_LAST_REFUSAL
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(refusal);
}

/// The last refusal of the process; nothing when no export refused.
pub fn the_last_refusal() -> Option<ARefusal> {
    THE_LAST_REFUSAL
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// The reason of the last refusal of the process, and the empty text when no
/// export refused.
pub fn the_reason_of_the_last_refusal() -> String {
    the_last_refusal()
        .map(|refusal| refusal.reason)
        .unwrap_or_default()
}

/// Forget the last refusal: a host that reads the reason of the call it just
/// made clears it first.
pub fn forget_the_last_refusal() {
    *THE_LAST_REFUSAL
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
}
