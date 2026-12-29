//! The shortcut of a Windows machine, against the shell itself.
//!
//! The shell of Windows takes the path of a shortcut as an absolute one: a
//! relative path is refused with `E_INVALIDARG` when the file is saved. The
//! binary of the reference writes the shortcut the script names, relative or
//! not, so the desktop makes the path absolute before it hands it over.

#![cfg(windows)]

use ahk::desktop::Files;
use ahk_box::windows::WindowsDesktop;

/// A shortcut whose path is relative is made where the script runs.
///
/// Measured on the binary of v2.1-alpha.39: `FileCreateShortcut("the
/// target", "a.lnk")` writes the file in the working directory and answers
/// the empty text. The tree handed the relative path to the shell, which
/// refused it with the number -2147024809 (0x80070057).
#[test]
fn a_shortcut_whose_path_is_relative_is_made_in_the_working_directory() {
    let directory = std::env::temp_dir().join(format!("ahk-box-shortcut-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the folder of the probe is made");
    let before = std::env::current_dir().expect("the working directory is read");
    std::env::set_current_dir(&directory).expect("the working directory moves");
    let mut desktop = WindowsDesktop::new();
    let answer = desktop.create_shortcut("the target", "a.lnk", "", "", "", "", "", 1, 1);
    let _ = std::env::set_current_dir(&before);
    assert!(answer.is_ok(), "{answer:?}");
    let made = directory.join("a.lnk");
    assert!(made.exists(), "the shortcut is not there: {made:?}");
    let _ = std::fs::remove_dir_all(&directory);
}

/// A shortcut whose path is absolute is made where it says.
#[test]
fn a_shortcut_whose_path_is_absolute_is_made_there() {
    let directory = std::env::temp_dir().join(format!("ahk-box-shortcut-abs-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the folder of the probe is made");
    let made = directory.join("b.lnk");
    let mut desktop = WindowsDesktop::new();
    let answer = desktop.create_shortcut(
        "the target",
        &made.to_string_lossy(),
        "",
        "",
        "",
        "",
        "",
        1,
        1,
    );
    assert!(answer.is_ok(), "{answer:?}");
    assert!(made.exists(), "the shortcut is not there: {made:?}");
    let _ = std::fs::remove_dir_all(&directory);
}
