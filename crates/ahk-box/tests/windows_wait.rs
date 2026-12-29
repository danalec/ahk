//! The waits of the tree, against the machine itself.
//!
//! A wait asks the machine about a window until the answer is the one that
//! is wanted. The case of this file is the title that is empty, which is
//! the title of no window at all: the v1 and the v2 ask for the last found
//! window, and the wait of this runtime does not have one.
//!
//! The window that the waits look at is made on a desktop that is **not**
//! the one of the user. The thread of the test goes to a desktop of its own
//! before the window is made, so that the window is visible for every call
//! of the machine -- the wait finds it by the title -- and it is never one
//! of the windows of the desktop of the user. The support is the module
//! `windowless` of the crate, the same one that the tests of the crate use.

#![cfg(windows)]

use ahk::desktop::{TitleMatch, WaitFor, WindowsRead};
use ahk_box::windows::desktop::windowless;
use ahk_box::windows::{gui, WindowsDesktop};

/// The window of the script, on a desktop that is not the one of the user.
///
/// The window is there while the wait runs, so that the answer of the wait
/// cannot be the one of a machine that has no window at all.
///
/// The thread of the test has to be on the desktop of the tests **before**
/// the window is made: the machine refuses to move a thread that owns a
/// window (the error 170, `ERROR_BUSY`), and a window that is made on that
/// desktop is never one of the windows of the desktop of the user. A thread
/// that cannot be moved makes no window at all -- a window of the desktop
/// of the user is not a window that a test of this tree opens.
fn a_window_on_the_desktop_of_the_tests() -> ahk_box::windows::gui::TheWindow {
    assert!(
        windowless::the_thread_is_on_the_desktop_of_the_tests(),
        "the thread of the test is on a desktop that is not the one of the user"
    );
    let mut window = gui::open_of_the_v1("the probe of the wait").expect("the window is made");
    gui::the_window_is_shown(&mut window, true);
    window
}

/// The wait with no title is the wait for no window at all.
///
/// Measured on the binary of v1.1.37.02: the `WinWaitClose` with no title
/// answers at once and leaves the `ErrorLevel` at zero. Measured on the
/// binary of v2.0.33: the `WinWaitClose()` with no title answers `1` at
/// once.
#[test]
fn the_wait_with_no_title_is_the_wait_for_no_window_at_all() {
    let _window = a_window_on_the_desktop_of_the_tests();
    let mut desktop = WindowsDesktop::new();
    let answer = desktop
        .window_wait("", TitleMatch::Exact, WaitFor::Close, 2_000, &[])
        .expect("the wait answers");
    assert_eq!(answer, Some(String::new()));
}

/// The wait that finds a window answers the identifier of it.
///
/// Measured on the binary of v2.0.33: the `WinWait("Magnifier")` answers
/// `1053368`, the identifier of the window.
#[test]
fn the_wait_that_finds_a_window_answers_the_identifier_of_it() {
    let window = a_window_on_the_desktop_of_the_tests();
    let mut desktop = WindowsDesktop::new();
    let answer = desktop
        .window_wait(
            "the probe of the wait",
            TitleMatch::Exact,
            WaitFor::Present,
            2_000,
            &[],
        )
        .expect("the wait answers");
    assert_eq!(answer, Some((window.handle as i64).to_string()));
}

/// The wait with no title does not wait for a window to come.
///
/// Measured on the binary of v2.0.33: the `WinWait()` with no title waits
/// for a window that never comes. The v1 waits the same way.
#[test]
fn the_wait_with_no_title_does_not_find_a_window() {
    let _window = a_window_on_the_desktop_of_the_tests();
    let mut desktop = WindowsDesktop::new();
    let answer = desktop
        .window_wait("", TitleMatch::Exact, WaitFor::Present, 500, &[])
        .expect("the wait answers");
    assert_eq!(answer, None);
}

/// The window of the waits is not one of the windows of the desktop of the
/// user.
///
/// The window is there for the machine -- the wait finds it by the title
/// and answers the identifier of it -- and it is on the desktop of the
/// thread of the test. It is not one of the windows of the interactive
/// desktop, and the watcher that reads that desktop every two milliseconds
/// never saw it while the test ran.
#[test]
fn the_window_of_the_waits_is_not_on_the_desktop_of_the_user() {
    // The watcher reads the interactive desktop and nothing else: it makes
    // no window, and it looks at the windows of the class of the GUIs.
    let watcher = windowless::the_watcher_of_the_user(&gui::the_class_of_the_gui());
    let window = a_window_on_the_desktop_of_the_tests();
    let mut desktop = WindowsDesktop::new();
    // The machine finds the window by the title: the waits of this file
    // are the waits of a window that is there.
    assert_eq!(
        desktop
            .window_wait(
                "the probe of the wait",
                TitleMatch::Exact,
                WaitFor::Present,
                2_000,
                &[],
            )
            .expect("the wait answers"),
        Some((window.handle as i64).to_string())
    );
    // The window is one of the windows of the desktop of the thread...
    assert!(
        windowless::the_windows_of_the_desktop_of_the_thread().contains(&window.handle),
        "the window of the test is on the desktop of the tests"
    );
    // ... and it is not one of the windows of the desktop of the user.
    assert!(
        !windowless::the_windows_of_the_interactive_desktop().contains(&window.handle),
        "the window of the test is not one of the windows of the interactive desktop"
    );
    // The watcher read the desktop of the user every two milliseconds
    // while the window was there, and it never saw it.
    std::thread::sleep(std::time::Duration::from_millis(40));
    assert!(
        !watcher.the_window_was_on_the_desktop_of_the_user(window.handle),
        "the window of the test was never on the desktop of the user"
    );
    watcher.stop();
}