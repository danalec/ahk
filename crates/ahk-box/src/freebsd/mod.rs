//! The desktop of a FreeBSD machine.
//!
//! The desktop of a FreeBSD is the X11 one, [`crate::x11`], and not the
//! lab box of `crate::desktop`: there is no `/dev/uinput` on the machine,
//! so the keyboard and the pointer of the lab box cannot exist, and the
//! X11 backend of XTEST can. A Mac has no X server at all, and its
//! desktop will be the CoreGraphics and the Accessibility of
//! [`crate::macos`]. The two desktops are separate, and this module is
//! where the FreeBSD one declares itself.
//!
//! The two machines do share a few primitives of the **data** layer, and
//! the whole of them is in [`crate::bsd`]: the table of processes read out
//! of `ps`, the layout of a BSD `sockaddr` (`network.rs`) and the number of
//! `O_NONBLOCK` (`sys.rs`). The sharing is one file and three declarations
//! with the two names written out; to undo it, give each machine its own
//! copy and delete the module. Nothing in the code of a desktop depends
//! on the two being together.

/// The desktop the runner makes by default on this machine.
///
/// WHY X11 and not the `uinput` of the other systems: a FreeBSD has no
/// uinput device, and the runner would otherwise start with a desktop that
/// refuses every key and every click. The X11 backend is picked only when
/// its symbols resolve (`crate::x11_available`), and a machine without
/// them still falls back to the lab box.
pub(crate) fn the_default_desktop() -> &'static str {
    "x11"
}
