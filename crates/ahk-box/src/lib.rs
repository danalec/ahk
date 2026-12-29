//! The lab box as a script target.
//!
//! `ahk-box` is the part of the runtime that touches the machine: the
//! keyboard of our own, the absolute pointer, the screen capture, the
//! commands. It runs **on the lab box**, because that is where the desktop
//! is.

pub mod atspi;
/// The data that the two BSDs share, and the whole of it.
///
/// WHY one module: a Mac and a FreeBSD both have no procfs mounted by
/// default, both read the table of processes out of `ps`, both put the
/// family of a `sockaddr` in the second byte and both fix `O_NONBLOCK` at
/// `0x4`. The module is named so that the sharing can be undone by
/// deleting it and giving each desktop its own copy.
pub mod bsd;
/// The words of the machine for the failures of the COM: the desktop of
/// Windows turns the number of the failure into them, and the bridge of
/// the guest of Linux turns the number the guest gave into the same words.
pub mod com_reason;
pub mod com_shims;
pub mod desktop;
pub mod drives;
pub mod errors;
pub mod files;
pub mod gui;
pub mod hotkeys;
pub mod keyboard;
pub mod keymap;
pub mod locks;
pub mod machine;
pub mod native;
pub mod network;
pub mod picture;
pub mod pictures;
pub mod pointer;
pub mod process;
pub mod raven;
pub mod script_endpoint;
pub mod registry;
pub mod sys;
pub mod trash;
/// The threads of the AHK_H: a whole script on a thread of the machine with
/// a desktop of its own, in the process of the script that made it.
pub mod threads;
pub mod v1_gui;
pub mod workers;
pub mod wayland;
/// The Windows APIs the box answers by itself, out of the facts of the
/// Linux machine: the desktop of Linux asks them before the guest.
pub mod windows_api;

/// The Windows desktop.
///
/// WHY: the crate of the desktops is the desktop of the machine the
/// script runs on, and a Windows machine is one of them. The module is
/// behind the `windows` configuration, and on every other host the crate
/// is the desktop of the lab box alone.
#[cfg(windows)]
pub mod windows;

/// The Linux Window Spy (AT-SPI2, Wayland/X11 snapshot, event log, GTK3 GUI).
///
/// `test` is included in the gate so pure formatting, theme resolution, and
/// JSON export tests compile and run on every host including Windows.
#[cfg(any(target_os = "linux", test))]
pub mod linux_spy;

/// The macOS desktop.
///
/// WHY: the crate of the desktops is the desktop of the machine the script
/// runs on, and a Mac is one of them. The half of the module that calls the
/// libraries of the machine is behind the configuration of macOS, and on
/// every other host the crate keeps compiling with no macOS surface at all.
///
/// WHY `test` is in the gate: the half of the module that is text alone --
/// the keys, the tools -- is compiled wherever the suite runs, so its tables
/// are read by the suite on every host, and not only on the one CI job that
/// is a Mac.
#[cfg(any(target_os = "macos", test))]
pub mod macos;

/// The desktop of a FreeBSD machine.
///
/// WHY a module of its own: a FreeBSD is not a Mac. The two share a few
/// primitives of the data layer (`crate::bsd`), and nothing of the desktop:
/// the desktop of a FreeBSD is the X11 of `crate::x11`, and the one of a
/// Mac is the CoreGraphics and the Accessibility of `crate::macos`. The
/// module says which one the FreeBSD uses, so that the choice is written
/// in one place and not hidden in a chain of `cfg`s.
#[cfg(target_os = "freebsd")]
pub mod freebsd;

/// The X11 desktop, on the two hosts whose display servers speak X11.
///
/// WHY: Xlib and XTEST are runtime `dlopen`s, so the module only exists
/// where an X server can be — Linux (Xorg and XWayland) and FreeBSD (X11).
/// On every other system the crate keeps compiling with no X11 surface at
/// all, and [`x11_available`] there answers `false`.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub mod x11;

pub use desktop::{BoxError, LabDesktop};
pub use keyboard::{ENUMERATION_WAIT, KEY_GAP, KEY_HOLD, Keyboard, KeyboardError};
pub use native::Libraries;
pub use pointer::{PRESS_HOLD, PRESS_SETTLE, Pointer, PointerError};

/// Whether the Xlib/XTEST symbol table resolved on this machine.
///
/// WHY: the caller asks this before choosing the X11 desktop, so a machine
/// without the libraries falls back to the uinput/Wayland backend instead of
/// failing at the first script statement. `dlopen` runs once, in the symbol
/// table, and the answer is cached.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub fn x11_available() -> bool {
    x11::available()
}

/// Whether the X11 desktop could be used on a host that has no X11 module.
///
/// WHY: the question is honest on every platform, so a caller does not need
/// its own `cfg` to ask it. On Windows and macOS there is no X11 backend and
/// the answer is `false`.
#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
pub fn x11_available() -> bool {
    false
}

/// Pure resolver behind [`desktop_kind`] for deterministic unit testing.
fn resolve_desktop_kind(
    ahk_desktop: Option<&str>,
    wayland_display: Option<&str>,
    xdg_session_type: Option<&str>,
    display: Option<&str>,
    x11_ok: bool,
) -> String {
    if let Some(kind) = ahk_desktop.filter(|v| !v.is_empty()) {
        return kind.to_string();
    }
    if cfg!(target_os = "freebsd") {
        #[cfg(target_os = "freebsd")]
        return crate::freebsd::the_default_desktop().to_string();
    }
    if cfg!(target_os = "linux") {
        let has_wayland = wayland_display.is_some_and(|v| !v.trim().is_empty());
        let session_is_x11 = xdg_session_type.is_some_and(|v| v.trim().eq_ignore_ascii_case("x11"));
        let has_display = display.is_some_and(|v| !v.trim().is_empty());
        if (session_is_x11 || !has_wayland) && has_display && x11_ok {
            return "x11".to_string();
        }
    }
    "uinput".to_string()
}

/// Which desktop the caller wants: `AHK_DESKTOP`, or the default of the
/// machine.
///
/// WHY: the X11 backend is additive. When `AHK_DESKTOP` is unset on Linux,
/// an active X11 session (`DISPLAY` without an overriding `WAYLAND_DISPLAY`,
/// or `XDG_SESSION_TYPE=x11`) with `libX11` selects `x11`; Wayland and headless
/// sessions keep `uinput`. FreeBSD defaults to X11 via [`crate::freebsd`].
pub fn desktop_kind() -> String {
    let ahk_desktop = std::env::var("AHK_DESKTOP").ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    let xdg_session_type = std::env::var("XDG_SESSION_TYPE").ok();
    let display = std::env::var("DISPLAY").ok();
    resolve_desktop_kind(
        ahk_desktop.as_deref(),
        wayland_display.as_deref(),
        xdg_session_type.as_deref(),
        display.as_deref(),
        x11_available(),
    )
}

#[cfg(test)]
mod lib_tests {
    use super::resolve_desktop_kind;

    #[test]
    fn desktop_kind_prefers_explicit_env_and_auto_detects_x11_on_linux() {
        assert_eq!(
            resolve_desktop_kind(Some("uinput"), None, Some("x11"), Some(":0"), true),
            "uinput"
        );
        if cfg!(target_os = "linux") {
            assert_eq!(
                resolve_desktop_kind(None, None, None, Some(":0"), true),
                "x11"
            );
            assert_eq!(
                resolve_desktop_kind(None, Some("wayland-0"), Some("x11"), Some(":0"), true),
                "x11"
            );
            assert_eq!(
                resolve_desktop_kind(None, Some("wayland-0"), None, Some(":0"), true),
                "uinput"
            );
            assert_eq!(
                resolve_desktop_kind(None, None, None, Some(":0"), false),
                "uinput"
            );
            assert_eq!(
                resolve_desktop_kind(None, None, None, None, true),
                "uinput"
            );
        }
    }
}
