// SPDX-License-Identifier: AGPL-3.0-only
//! The includes of a script: the files it asks for, and the refusals of them.
//!
//! The rules are the ones of the official binaries, and each test says where
//! its rule comes from:
//!
//! * Measured on the binary of the v2.0.33: an `#Include` that is inside a
//!   comment is not an include, and the script that has one loads.
//! * Measured on the binary of the v2.0.33: a library that is not there is
//!   refused with "Script library not found." and the line of the directive.
//! * Measured on the binary of the v1.1.37.02: the words of the v1 are
//!   "Function library not found.".
//! * Measured on the binary of the v2.0.33: a file that cannot be opened is
//!   refused with `#Include file "<the path as it was written>" cannot be
//!   opened.`, and the line of the directive.

use std::path::{Path, PathBuf};

use ahk::dialect::{self, Dialect};
use ahk_cli::includes::{THE_REQUIREMENTS_MARKER, resolve_includes};

/// The refusal of the includes of a source, and the line it is in.
fn the_refusal_of(
    source: &str,
    dialect: &'static dyn Dialect,
) -> Option<(String, u32)> {
    match resolve_includes(source, Path::new("."), None, &mut Vec::new(), dialect) {
        Ok(_) => None,
        Err(refusal) => Some((refusal.message, refusal.line)),
    }
}

/// The refusal of the includes of a source whose directory is the one the
/// test made, and the line it is in.
fn the_refusal_in(
    source: &str,
    directory: &Path,
    dialect: &'static dyn Dialect,
) -> Option<(String, u32)> {
    match resolve_includes(source, directory, None, &mut Vec::new(), dialect) {
        Ok(_) => None,
        Err(refusal) => Some((refusal.message, refusal.line)),
    }
}

/// A directory of the test, made under the temporary directory.
fn a_test_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("ahk-includes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the test directory is made");
    directory
}

/// The `#Requires` of an included file is marked with the line it has
/// after the file is put in place.
///
/// The v2.1 says such a directive does not set the compatibility mode of
/// the module that includes it (alpha.34). The runtime reads the marker
/// as a comment, so no line of the script moves because of it.
#[test]
fn a_requirement_of_an_include_is_marked_with_its_resolved_line() {
    let directory = a_test_directory("requirement-in-an-include");
    let included = directory.join("included.ahk");
    std::fs::write(
        &included,
        "#Requires AutoHotkey 2.0\nMsgBox \"included\"\n",
    )
    .expect("the included file is written");
    let source = format!(
        "#Include \"{}\"\nMsgBox \"main\"\n",
        included.display()
    );
    let resolved = resolve_includes(
        &source,
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the include is found");
    assert!(
        resolved.contains(&format!("{THE_REQUIREMENTS_MARKER} 1")),
        "the requirement of the first resolved line is marked: {resolved}"
    );
    let _ = std::fs::remove_dir_all(&directory);

    // A requirement two files down is marked with the line it has in the
    // finished tree, and not with the line of its own file.
    let directory = a_test_directory("requirement-in-a-nested-include");
    let inner = directory.join("inner.ahk");
    let outer = directory.join("outer.ahk");
    std::fs::write(&inner, "#Requires AutoHotkey 2.0\nMsgBox \"inner\"\n")
        .expect("the inner file is written");
    std::fs::write(
        &outer,
        format!("#Include \"{}\"\nMsgBox \"outer\"\n", inner.display()),
    )
    .expect("the outer file is written");
    let source = format!("#Include \"{}\"\nMsgBox \"main\"\n", outer.display());
    let resolved = resolve_includes(
        &source,
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the include is found");
    assert!(
        resolved.contains(&format!("{THE_REQUIREMENTS_MARKER} 1")),
        "the nested requirement is the first line of the tree: {resolved}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// An `#Include` that is inside a block comment is not an include.
///
/// Measured on the binary of the v2.0.33: the script that has an
/// `#Include <ActiveScript>` inside a `/* ... */` block loads, and the
/// directive of the block is of no account.
#[test]
fn an_include_inside_a_block_comment_is_not_an_include() {
    let source = "/*\n#Include <adash>\n*/\nFileAppend(\"the comment is not an include\", \"*\")\n";
    assert!(
        the_refusal_of(source, dialect::v2()).is_none(),
        "the include of the comment is not resolved"
    );
}

/// An `#Include` that is inside a comment of a line is not an include.
///
/// Measured on the binary of the v2.0.33: the `;` of a comment begins it,
/// and the directive that follows it is of no account.
#[test]
fn an_include_inside_a_line_comment_is_not_an_include() {
    let source = "; #Include <adash>\nFileAppend(\"the comment is not an include\", \"*\")\n";
    assert!(
        the_refusal_of(source, dialect::v2()).is_none(),
        "the include of the comment is not resolved"
    );
}

/// An `#Include` with no parameter is refused with the words of the official.
///
/// Measured on the binary of the v2.0.33: the directive with no parameter is
/// refused with "Parameter #1 required" and the line of the directive after
/// it (`ERR_PARAM1_REQUIRED`).
#[test]
fn an_include_with_no_parameter_is_refused_with_the_words_of_the_official() {
    let Some((message, line)) = the_refusal_of("#Include\n", dialect::v2()) else {
        panic!("the directive with no parameter is refused");
    };
    assert_eq!(message, "Parameter #1 required\n     Specifically: #Include");
    assert_eq!(line, 1);
}

/// An `#Include` whose parameter is empty is refused with the words of the
/// official.
///
/// Measured on the binary of the v2.0.33: the directive whose parameter is
/// empty is refused with "Parameter #1 invalid." (`ERR_PARAM1_INVALID`).
#[test]
fn an_include_with_an_empty_parameter_is_refused_with_the_words_of_the_official() {
    let Some((message, line)) = the_refusal_of("#Include \"\"\n", dialect::v2()) else {
        panic!("the directive with an empty parameter is refused");
    };
    assert_eq!(message, "Parameter #1 invalid.");
    assert_eq!(line, 1);
}

/// A library that is not there is refused with the words of the official.
///
/// Measured on the binary of the v2.0.33: the script that asks for a
/// library that is not there is refused with "Script library not found."
/// and the line of the directive after it.
#[test]
fn a_library_that_is_not_there_is_refused_with_the_words_of_the_official() {
    let source = "FileAppend(\"x\", \"*\")\n\n#Include <adash>\n";
    let Some((message, line)) = the_refusal_of(source, dialect::v2()) else {
        panic!("the library that is not there is refused");
    };
    assert_eq!(
        message,
        "Script library not found.\n     Specifically: #Include <adash>"
    );
    assert_eq!(line, 3, "the line of the directive is the line of the refusal");
}

/// The byte order mark is not a part of the line that the refusal names.
///
/// Measured on the binary of the v2.0.33 on 2026-11-26: the byte order mark
/// names the encoding of the script, and the `#Include <adash>` of a script
/// that begins with the mark is refused with the directive and not with the
/// mark.
#[test]
fn the_byte_order_mark_is_not_a_part_of_the_refusal() {
    let source = "\u{feff}#Include <adash>\n";
    let Some((message, line)) = the_refusal_of(source, dialect::v2()) else {
        panic!("the library that is not there is refused");
    };
    assert_eq!(
        message,
        "Script library not found.\n     Specifically: #Include <adash>"
    );
    assert_eq!(line, 1, "the line of the directive is the line of the refusal");
}

/// The words of the refusal of a library are the ones of the dialect.
///
/// Measured on the binary of the v1.1.37.02: the v1 refuses a library that
/// is not there with "Function library not found." and not with the words
/// of the v2.
#[test]
fn the_v1_refuses_a_library_with_the_words_of_the_v1() {
    let source = "#Include <adash>\n";
    let Some((message, line)) = the_refusal_of(source, dialect::v1()) else {
        panic!("the library that is not there is refused");
    };
    assert_eq!(
        message,
        "Function library not found.\n     Specifically: #Include <adash>"
    );
    assert_eq!(line, 1);
}

/// The `Specifically` of the refusal names the directive and its argument.
///
/// Measured on the binary of the v2.0.33: the comment that follows the
/// directive is not a part of the line that the refusal names.
#[test]
fn the_refusal_names_the_directive_and_not_the_comment_that_follows_it() {
    let source = "#Include <adash> ; the library of the script\n";
    let Some((message, _line)) = the_refusal_of(source, dialect::v2()) else {
        panic!("the library that is not there is refused");
    };
    assert_eq!(
        message,
        "Script library not found.\n     Specifically: #Include <adash>"
    );
}

/// A file that is not there is refused with the words of the official.
///
/// Measured on the binary of the v2.0.33: the file that cannot be opened is
/// refused with the path as the script wrote it, and not with the path of
/// the disk.
#[test]
fn a_file_that_is_not_there_is_refused_with_the_words_of_the_official() {
    let source = "FileAppend(\"x\", \"*\")\n#Include \"nope.ahk\"\n";
    let Some((message, line)) = the_refusal_of(source, dialect::v2()) else {
        panic!("the file that is not there is refused");
    };
    assert_eq!(message, "#Include file \"nope.ahk\" cannot be opened.");
    assert_eq!(line, 2, "the line of the directive is the line of the refusal");
}

/// The v1 names the file as the script wrote it, the quotes included.
///
/// Measured on the binary of the v1.1.37.02: the name of the file of the
/// v1 is the text as it was written, and the refusal of the file that is
/// not there names it with the quotes: the `#Include "nope.ahk"` is refused
/// with `#Include file ""nope.ahk"" cannot be opened.`.
#[test]
fn the_v1_names_the_file_that_is_not_there_with_the_quotes() {
    let source = "FileAppend(\"x\", \"*\")\n#Include \"nope.ahk\"\n";
    let Some((message, line)) = the_refusal_of(source, dialect::v1()) else {
        panic!("the file that is not there is refused");
    };
    assert_eq!(message, "#Include file \"\"nope.ahk\"\" cannot be opened.");
    assert_eq!(line, 2, "the line of the directive is the line of the refusal");
}

/// The `*i` of the v1 is looked for in the text as it was written, and the
/// quotes are a part of it.
///
/// Measured on the binary of the v1.1.37.02: the `#Include "*i
/// a-file.ahk"` of the v1 is refused with `#Include file ""*i
/// a-file.ahk"" cannot be opened.`, and the option of the v1 outside the
/// quotes is the one of the v2: the `#Include *i a-file.ahk` runs the
/// script.
#[test]
fn the_star_i_of_the_v1_is_not_in_the_quotes() {
    let source = "#Include \"*i a-file-that-is-not-there.ahk\"\n";
    let Some((message, _line)) = the_refusal_of(source, dialect::v1()) else {
        panic!("the file that is not there is refused");
    };
    assert_eq!(
        message,
        "#Include file \"\"*i a-file-that-is-not-there.ahk\"\" cannot be opened."
    );
}

/// An `#Include` that names a directory is not a refusal.
///
/// Measured on the binary of the v2.0.33: the directory becomes the working
/// directory of the rest of the load, and the line itself is of no account.
#[test]
fn an_include_that_names_a_directory_is_not_a_refusal() {
    let directory = a_test_directory("include-that-names-a-directory");
    let source = format!("#Include \"{}\"\n", directory.display());
    let resolved = resolve_includes(
        &source,
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the directory is not a refusal");
    assert!(
        !resolved.contains("cannot be opened"),
        "the directory is not a file that cannot be opened: {resolved}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The file of a library that is there is put in the script.
#[test]
fn a_library_that_is_there_is_put_in_the_script() {
    let directory = a_test_directory("library-that-is-there");
    let library = directory.join("Lib");
    std::fs::create_dir_all(&library).expect("the Lib folder is made");
    std::fs::write(library.join("adash.ahk"), "FileAppend(\"the library\", \"*\")\n")
        .expect("the library is written");
    let source = "#Include <adash>\n";
    let resolved = resolve_includes(
        source,
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the library is found");
    assert!(
        resolved.contains("the library"),
        "the library is in the script: {resolved}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The file of an include that is there is put in the script.
#[test]
fn a_file_that_is_there_is_put_in_the_script() {
    let directory = a_test_directory("file-that-is-there");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "FileAppend(\"the included\", \"*\")\n")
        .expect("the included file is written");
    let source = format!("#Include \"{}\"\n", included.display());
    let resolved = resolve_includes(
        &source,
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the file is found");
    assert!(
        resolved.contains("the included"),
        "the file is in the script: {resolved}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The v1 keeps the quotes of the name of an include: a file that is there is
/// refused when its name is quoted.
///
/// Measured on the binary of v1.1.37.02: the quotes of the v1 are a part of
/// the name of the file, so the `#Include "a-file-that-is-there.ahk"` is
/// refused with `#Include file ""a-file-that-is-there.ahk"" cannot be
/// opened.` even when the file is there, and the same name written without
/// the quotes puts the file in the script. A quoted name of a library is not
/// a library either: the `#Include "<adash>"` is refused with `#Include file
/// ""<adash>"" cannot be opened.`. The option `*i` outside the quotes asks
/// for a file that is not there to be skipped, and the quotes are a part of
/// the name that follows it: the `#Include *i "a-file-that-is-there.ahk"`
/// runs the script and puts nothing in, and the `#Include *i
/// a-file-that-is-there.ahk` puts the file in. The v2 strips the quotes, and
/// the quoted name of a file that is there is put in the script.
#[test]
fn the_v1_keeps_the_quotes_of_the_name_of_an_include() {
    let directory = a_test_directory("v1-quotes-of-an-include");
    let included = directory.join("a-file-that-is-there.ahk");
    std::fs::write(&included, "FileAppend, % \"the included\", *\n")
        .expect("the included file is written");

    // The quoted name of the v1 is refused, whatever the path is.
    let quoted_relative = "#Include \"a-file-that-is-there.ahk\"\n".to_string();
    let quoted_absolute = format!("#Include \"{}\"\n", included.display());
    for (source, name) in [
        (quoted_relative, "a-file-that-is-there.ahk".to_string()),
        (quoted_absolute, included.display().to_string()),
    ] {
        let Some((message, line)) = the_refusal_in(&source, &directory, dialect::v1()) else {
            panic!("the quoted include of the v1 is refused: {source}");
        };
        assert_eq!(
            message,
            format!("#Include file \"\"{name}\"\" cannot be opened."),
            "{source}"
        );
        assert_eq!(line, 1, "{source}");
    }

    // The name written without the quotes puts the file in the script.
    let resolved = resolve_includes(
        "#Include a-file-that-is-there.ahk\n",
        &directory,
        None,
        &mut Vec::new(),
        dialect::v1(),
    )
    .expect("the include of the v1 is found");
    assert!(
        resolved.contains("the included"),
        "the file is in the script: {resolved}"
    );

    // A quoted name of a library is not a library.
    let Some((message, _line)) = the_refusal_in("#Include \"<adash>\"\n", &directory, dialect::v1())
    else {
        panic!("the quoted library of the v1 is refused");
    };
    assert_eq!(message, "#Include file \"\"<adash>\"\" cannot be opened.");

    // The option outside the quotes: the name that follows it keeps its
    // quotes, and no file has them, so the file is skipped.
    let resolved = resolve_includes(
        "#Include *i \"a-file-that-is-there.ahk\"\n",
        &directory,
        None,
        &mut Vec::new(),
        dialect::v1(),
    )
    .expect("the option skips the file whose name keeps its quotes");
    assert!(
        !resolved.contains("the included"),
        "the file is skipped: {resolved}"
    );

    let resolved = resolve_includes(
        "#Include *i a-file-that-is-there.ahk\n",
        &directory,
        None,
        &mut Vec::new(),
        dialect::v1(),
    )
    .expect("the option of the file that is there");
    assert!(
        resolved.contains("the included"),
        "the file is in the script: {resolved}"
    );

    // The v2 strips the quotes.
    let resolved = resolve_includes(
        "#Include \"a-file-that-is-there.ahk\"\n",
        &directory,
        None,
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the include of the v2 is found");
    assert!(
        resolved.contains("the included"),
        "the file is in the script: {resolved}"
    );

    let _ = std::fs::remove_dir_all(&directory);
}

/// The `#Include %A_LineFile%\..\Other.ahk` idiom names the folder of the
/// file that includes, even though `A_LineFile` is a file: Windows resolves
/// the `..` by the text of the path, and so does the tree on every system.
#[test]
fn an_include_relative_to_a_line_file_resolves_the_parent_lexically() {
    let directory = a_test_directory("line-file-parent");
    let main = directory.join("main.ahk");
    std::fs::write(directory.join("Other.ahk"), "MsgBox \"other\"\n")
        .expect("the included file is written");
    let source = "#Include %A_LineFile%\\..\\Other.ahk\nMsgBox \"main\"\n";
    std::fs::write(&main, source).expect("the main file is written");
    let resolved = resolve_includes(
        source,
        &directory,
        Some(&main),
        &mut Vec::new(),
        dialect::v2(),
    )
    .expect("the include of the sibling file resolves");
    assert!(resolved.contains("MsgBox \"other\""), "{resolved}");
    let _ = std::fs::remove_dir_all(&directory);
}
