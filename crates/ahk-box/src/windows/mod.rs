//! The Windows desktop of the runtime.
//!
//! The `ahk-box` crate is the desktop of the lab box -- a Linux machine
//! with uinput, Wayland and `grim`. This module is the other one: the
//! desktop of a Windows machine, with the keyboard of `user32`, the
//! windows of `user32`, the registry of `advapi32` and the processes of
//! `kernel32`.
//!
//! The runtime does no I/O of its own: a desktop answers the questions
//! of the `Desktop` trait of the `ahk` crate, and every question that
//! the machine cannot answer fails with the reason, and never answers
//! `false`.
//!
//! The module is behind the `windows` configuration: on a host that is
//! not Windows it is not here, and the crate of the desktops is the
//! desktop of the lab box alone.

pub mod audio;
pub mod clipboard;
pub mod com;
pub mod controls;
pub mod desktop;
pub mod dialogs;
pub(crate) mod dyn_api;
pub mod events;
pub mod files;
/// The guard of a call into the machine.
///
/// WHY the architecture: the guard puts the call back where it was, and it
/// reads the context of the thread of the machine -- and the registers of
/// the context are the ones of the architecture: the `Rsp` of the
/// sixty-four bits and the `Esp` of the thirty-two. The trampoline of the
/// call is of the sixty-four bits only, and a machine that has no
/// trampoline refuses the call before it reaches the machine -- so the
/// guard of the thirty-two bits is not here.
#[cfg(target_arch = "x86_64")]
pub mod guard;
pub mod gui;
pub mod hotkeys;
pub mod imagelist;
pub mod inputhook;
pub mod keyboard;
pub mod machine;
pub mod listview;
/// The modules that the machine loads into its own memory: the loader of a
/// PE, the exports of it and its resources.
pub mod memory;
pub mod mixer;
pub mod menu;
pub mod messages;
pub mod network;
pub mod picker;
pub mod pictures;
pub mod pointer;
pub mod processes;
pub mod screen;
pub mod sound;
pub mod spy_events;
pub mod spy_gui;
pub mod state;
pub mod styles;
pub mod topology;
pub mod sys;
pub mod tooltip;
pub mod toplevel;
pub mod treeview;
pub mod uia;
pub mod workers;
pub mod trash;

pub use desktop::WindowsDesktop;
