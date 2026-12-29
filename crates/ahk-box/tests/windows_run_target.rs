//! The target of a `Run` that names nothing, against the desktop of Windows.
//!
//! Measured on the binaries of v2.0.33 and of v2.1-alpha.39: a target that
//! names no program of the machine, no file of it and no address is a failure
//! -- "Failed attempt to launch program or document:" -- and no console is
//! started for it. The tree used to hand such a target to `cmd /c`, which
//! started a console on the desktop of the person and answered the pid of
//! that console as if it were the program.
//!
//! Every target of these tests cannot exist on any machine, and the refusal
//! happens before the shell of the machine is asked: nothing is launched, and
//! no window is put up.

#![cfg(windows)]

use ahk::desktop::Processes;
use ahk_box::windows::WindowsDesktop;

/// The targets of the table that was measured on the binaries.
const THE_TARGETS: [&str; 6] = [
    "nothere arg1",
    "nothere",
    "nothere.exe arg1",
    "C:\\no such dir\\app.exe arg1",
    "\"C:\\no such dir\\app.exe\" arg1",
    "Z:\\no-such-program.exe arg1 arg2",
];

/// A target that names nothing is refused by the `Run` and by the `RunWait`,
/// and the reason of the machine is not empty.
#[test]
fn a_target_that_names_nothing_is_refused() {
    let mut desktop = WindowsDesktop::new();
    for target in THE_TARGETS {
        let answer = desktop.launch_shown(target, "", "");
        let reason = answer.expect_err(&format!("the Run started something: {target}"));
        assert!(!reason.is_empty(), "{target}");
        let answer = desktop.run_and_wait_shown(target, "", "");
        let reason = answer.expect_err(&format!("the RunWait started something: {target}"));
        assert!(!reason.is_empty(), "{target}");
    }
}

/// The same refusal when the `Run` names the folder of the work and the
/// options of the window: the folder of the work is not the place of a target
/// that cannot exist.
#[test]
fn a_target_that_names_nothing_is_refused_with_a_folder_and_options() {
    let mut desktop = WindowsDesktop::new();
    for target in THE_TARGETS {
        let answer = desktop.launch_shown(target, "C:\\no such dir", "Hide");
        assert!(answer.is_err(), "{target}: {answer:?}");
        let answer = desktop.run_and_wait_shown(target, "C:\\no such dir", "Max");
        assert!(answer.is_err(), "{target}: {answer:?}");
    }
}
