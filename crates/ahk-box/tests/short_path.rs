//! The short path of a path on the two backends of the box.
//!
//! The short path is a method of the `Files` trait that only the desktop of a
//! Windows machine answered: the lab desktop and the x11 backend inherited the
//! refusal of the trait, and the two short names of a turn of a `Loop Files`
//! (`A_LoopFileShortName` and `A_LoopFileShortPath`) were refused on them.
//!
//! The box is not a Windows machine: the volume of it keeps the name of an
//! entry and makes no 8.3 name of it. The rule of the method is the one the
//! machine of Windows carries for a volume that makes no short name -- the
//! short path is the path as it was asked -- and the refusal is the one of the
//! machine for a path that names no entry. The Windows backend is the
//! reference of both halves of the rule.
//!
//! WHY the file is gated: the x11 backend is a module of Linux and of FreeBSD
//! (`crate::x11`), and a machine of Windows has no such backend to ask. The
//! lab desktop is asked on the host it runs on.

#![cfg(any(target_os = "linux", target_os = "freebsd"))]

use ahk::desktop::Files;

use ahk_box::desktop::LabDesktop;
use ahk_box::x11::X11Desktop;

/// The folder of the crate, which every test of the file runs in.
fn the_folder_of_the_crate() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// A folder of the test, made empty, with the name of the test in it.
fn a_folder_of_the_test(name: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("ahk-box-short-path-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the folder of the test");
    folder
}

/// The answer of the two backends of the box, asked the short path of a path.
fn the_answer_of_the_two_backends(path: &str) -> (Result<String, String>, Result<String, String>) {
    let mut lab = LabDesktop::new();
    let mut x11 = X11Desktop::new();
    (lab.short_path_of(path), x11.short_path_of(path))
}

/// The refusal of a backend without the capability, which is not the answer
/// of a machine.
const THE_REFUSAL_OF_THE_TRAIT: &str = "this desktop cannot tell the short path of a path";

/// The short path of a file that is there is the path itself.
///
/// The volume of the box makes no 8.3 name: the name of an entry is the name
/// that was written, so the short form of a component is the component, and
/// the short path of the whole path is the path. The answer of the two
/// backends is one answer: the x11 backend is the desktop of the box with
/// another keyboard and another pointer, and the file system of it is the
/// same one.
#[test]
fn the_short_path_of_a_file_on_the_box_is_the_path_itself() {
    let path = the_folder_of_the_crate().join("Cargo.toml");
    let asked = path.to_string_lossy().into_owned();
    let (by_the_box, by_the_x11) = the_answer_of_the_two_backends(&asked);
    assert_eq!(
        by_the_box,
        Ok(asked.clone()),
        "the box says the short path of a file that is there is the path itself"
    );
    assert_eq!(
        by_the_x11,
        Ok(asked.clone()),
        "the two backends of the box are one machine"
    );
    assert!(
        std::path::Path::new(&asked).is_file(),
        "{asked} is not the file that was asked"
    );
}

/// The short path of a path that is relative is the path itself.
///
/// The machine reads a relative path from the folder the run is in, and a
/// component of it that names an entry stays the component.
#[test]
fn the_short_path_of_a_relative_path_is_the_path_itself() {
    let asked = "Cargo.toml";
    let (by_the_box, by_the_x11) = the_answer_of_the_two_backends(asked);
    assert_eq!(by_the_box, Ok(asked.to_string()));
    assert_eq!(by_the_x11, Ok(asked.to_string()));
}

/// A name that a volume of 8.3 names would shorten is not shortened by the
/// volume of the box.
///
/// The long name of a folder and the long name of a file of it are the names
/// the volume keeps: the kernel makes no "ALONGF~1" of them, so the answer is
/// the path that was asked. A tree that made the name up would answer another
/// path, and the whole point of asking the machine is that it does not.
#[test]
fn a_long_name_is_not_shortened_on_the_box() {
    let folder = a_folder_of_the_test("long-name");
    let inner = folder.join("a long folder name");
    std::fs::create_dir_all(&inner).expect("the long folder of the test");
    let path = inner.join("a long name of a file.txt");
    std::fs::write(&path, "hello").expect("the file of the test");
    let asked = path.to_string_lossy().into_owned();
    let (by_the_box, by_the_x11) = the_answer_of_the_two_backends(&asked);
    assert_eq!(by_the_box, Ok(asked.clone()), "{asked}");
    assert_eq!(by_the_x11, Ok(asked.clone()), "{asked}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A path that names no entry is the failure of the machine on the two
/// backends, in the words of the machine.
///
/// The Windows backend answers the same kind of refusal -- the failure of the
/// machine and not a path it made up -- and the code of the system is the one
/// the tree carries for a file that is not there. The refusal is not the one
/// of a backend without the capability: the box can answer the question.
#[test]
fn a_path_that_is_not_there_is_refused_by_the_two_backends() {
    let path = the_folder_of_the_crate().join("there is no such file.toml");
    let asked = path.to_string_lossy().into_owned();
    let (by_the_box, by_the_x11) = the_answer_of_the_two_backends(&asked);
    let reason = by_the_box.expect_err("a path that is not there has no short path");
    assert_eq!(
        by_the_x11,
        Err(reason.clone()),
        "the two backends of the box say the same"
    );
    assert_eq!(
        reason, "(2) The system cannot find the file specified.",
        "the refusal is not the one of the machine"
    );
    assert!(
        !reason.contains(THE_REFUSAL_OF_THE_TRAIT),
        "{reason} is the refusal of a backend without the capability"
    );
}
