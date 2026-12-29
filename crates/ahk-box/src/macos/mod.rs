//! The desktop of a Mac.
//!
//! The tree declares by hand the calls it needs of the machine -- the way
//! `x11.rs` declares `dlopen` and `sys.rs` declares `ioctl` -- and this is
//! the module that holds them: [`ffi`] is the whole of what the tree takes
//! from CoreFoundation, CoreGraphics, the Accessibility of
//! ApplicationServices, the Carbon of the hotkeys and the C library, and
//! [`keys`] is the bridge from the names the runtime gives a key to the
//! virtual keys of the Mac (`kVK_*`).
//!
//! No crate of bindings is a dependency of the tree: the frameworks are
//! linked, and the declarations are here.
//!
//! The half of the module that is text alone -- [`keys`], [`tools`] and the
//! texts of [`dialogs`] -- is compiled wherever the suite runs, so its tables
//! and its parsers are read by the suite on every host and not only on the one
//! CI job that is a Mac. The half that calls the libraries of the machine is
//! behind the configuration of macOS, and on every other host the crate keeps
//! compiling with no macOS surface at all.

pub mod accessibility;
/// WHY `test` is in the gate: the shape of the script is pure, and the
/// suite reads it on every host and not only on the one CI job that is a
/// Mac.
#[cfg(any(target_os = "macos", test))]
pub mod applescript;
#[cfg(target_os = "macos")]
pub mod desktop;
pub mod dialogs;
#[cfg(target_os = "macos")]
pub mod ffi;
#[cfg(any(target_os = "macos", test))]
pub mod hotkeys;
pub mod keys;
#[cfg(target_os = "macos")]
pub mod screen;
#[cfg(target_os = "macos")]
pub mod sound;
pub mod tools;
pub mod windows;
