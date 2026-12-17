//! The measured tables of [`ahk_dll::contract`] against the binaries of the
//! fork they were measured on.
//!
//! The test **reads the files and nothing else**: no binary of the fork is
//! run, and no export of the fork is called. When a binary is not on the
//! machine the test says so and passes -- the table is the contract, and a
//! machine without the binaries cannot contradict it.
//!
//! The binaries are found the way `scripts/measure-ahk-h.py` finds the
//! releases: by walking up from the crate for a sibling directory, with an
//! environment variable (`AHK_H1`, `AHK_H2`, `AHK_H1_DLL`) that wins.

use std::path::{Path, PathBuf};

use ahk_dll::contract::{
    AFunction, THE_CLASSES, THE_FUNCTIONS_OF_THE_H1, THE_FUNCTIONS_OF_THE_H2,
    THE_NAMES_THE_DLL_OF_THE_H1_ADDS, the_names,
};
use ahk_dll::pe::{Image, find_all, the_bytes_of_a_guid, the_bytes_of_a_text};

/// The first of the candidates that is a file, looking in every directory
/// above the crate.
fn the_binary(said: &str, candidates: &[(&str, &str)]) -> Option<PathBuf> {
    if let Ok(path) = std::env::var(said) {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let mut at = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        for (sibling, relative) in candidates {
            let candidate = at.join(sibling).join(relative);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if !at.pop() {
            return None;
        }
    }
}

/// The image of a binary, or the reason it is not read.
fn the_image(path: &Path) -> Result<Image<'static>, String> {
    // The bytes are read into a leak so that the image can borrow them for
    // the whole test: a test reads one file at a time and ends with it.
    let bytes: &'static [u8] = Box::leak(
        std::fs::read(path)
            .map_err(|reason| format!("{path:?} is not read: {reason}"))?
            .into_boxed_slice(),
    );
    Image::parse(bytes)
}

/// What a table says and what the binary holds, side by side.
fn the_export_table_of(image: &Image<'_>) -> Result<Vec<(String, u16)>, String> {
    let mut out = Vec::new();
    for export in image.exports()? {
        out.push((
            export.name.clone().unwrap_or_default(),
            export.ordinal,
        ));
    }
    out.sort_by_key(|(_, ordinal)| *ordinal);
    Ok(out)
}

/// The names and the ordinals of a table, the way the binary lists them.
fn the_table_of(functions: &'static [AFunction]) -> Vec<(String, u16)> {
    let mut out: Vec<(String, u16)> = the_names(functions)
        .iter()
        .map(|(name, ordinal)| ((*name).to_string(), *ordinal))
        .collect();
    out.sort_by_key(|(_, ordinal)| *ordinal);
    out
}

/// Every name of a function of the table is at one address of the binary,
/// and no export of the binary is a forwarder.
fn the_names_of_a_function_share_one_address(
    image: &Image<'_>,
    functions: &'static [AFunction],
) -> Result<(), String> {
    let exports = image.exports()?;
    for function in functions {
        let mut places = Vec::new();
        for (name, _) in function.names {
            let export = exports
                .iter()
                .find(|export| export.name.as_deref() == Some(*name))
                .ok_or_else(|| format!("{name} is not in the binary"))?;
            if export.forwarder.is_some() {
                return Err(format!("{name} is a forwarder"));
            }
            places.push(export.address);
        }
        if places.windows(2).any(|pair| pair[0] != pair[1]) {
            return Err(format!("the names of {} are not one address", function.name));
        }
    }
    Ok(())
}

#[test]
fn the_table_of_the_v1_is_the_one_of_the_binary() {
    let Some(path) = the_binary(
        "AHK_H1",
        &[
            ("ahk-headless", "bin/h-v1/AutoHotkey.exe"),
            ("ahk_H-v1-headless", "bin/x64w/AutoHotkey.exe"),
        ],
    ) else {
        eprintln!("the binary of the v1-H is not on this machine: the table is not checked");
        return;
    };
    let image = the_image(&path).expect("the image is read");
    assert_eq!(image.machine(), 0x8664);
    assert_eq!(image.machine_name(), "x86-64");
    assert!(image.is_64());
    assert!(!image.is_dll(), "the binary measured is an exe");
    assert_eq!(image.library_name().as_deref(), Some("AutoHotkey.exe"));
    let held = the_export_table_of(&image).expect("the exports are read");
    assert_eq!(held.len(), 91);
    assert_eq!(held, the_table_of(THE_FUNCTIONS_OF_THE_H1));
    the_names_of_a_function_share_one_address(&image, THE_FUNCTIONS_OF_THE_H1)
        .expect("every function is one address");
    assert!(image.the_ordinals_without_a_name().expect("read").is_empty());
    let version = image.version_strings();
    assert!(
        version
            .iter()
            .any(|(name, value)| name == "FileDescription"
                && value == "AutoHotkey_H Unicode 64-bit"),
        "the version resource says what the architecture is: {version:?}"
    );
    assert!(
        version
            .iter()
            .any(|(name, value)| name == "FileVersion" && value == "1.1.37.02")
    );
    let fixed = image.the_fixed_version().expect("the fixed version is read");
    assert_eq!(fixed.file, [1, 1, 37, 2]);
}

#[test]
fn the_table_of_the_v2_is_the_one_of_the_binary() {
    let Some(path) = the_binary(
        "AHK_H2",
        &[
            ("ahk-headless", "bin/h-v2/AutoHotkey.exe"),
            ("ahk_H-v2-headless", "bin/x64w/AutoHotkey.exe"),
        ],
    ) else {
        eprintln!("the binary of the v2-H is not on this machine: the table is not checked");
        return;
    };
    let image = the_image(&path).expect("the image is read");
    assert_eq!(image.machine(), 0x8664);
    assert!(image.is_64());
    assert!(!image.is_dll());
    let held = the_export_table_of(&image).expect("the exports are read");
    assert_eq!(held.len(), 17);
    assert_eq!(held, the_table_of(THE_FUNCTIONS_OF_THE_H2));
    the_names_of_a_function_share_one_address(&image, THE_FUNCTIONS_OF_THE_H2)
        .expect("every function is one address");
    let version = image.version_strings();
    assert!(
        version
            .iter()
            .any(|(name, value)| name == "FileVersion" && value == "2.0-beta.1"),
        "the measured revision is the beta.1: {version:?}"
    );
    // The two data exports are in a section that is written, and the
    // fifteen functions are in a section that is code.
    for export in image.exports().expect("the exports are read") {
        let name = export.name.clone().unwrap_or_default();
        let is_a_datum = name.starts_with("g_");
        assert_eq!(
            export.is_data, is_a_datum,
            "{name} is {}",
            if is_a_datum { "a datum" } else { "code" }
        );
        assert_eq!(
            export.section.as_deref(),
            if is_a_datum { Some(".data") } else { Some(".text") }
        );
    }
}

#[test]
fn the_names_the_dll_adds_are_the_ones_of_the_release_dll() {
    let Some(path) = the_binary("AHK_H1_DLL", &[("ahkdll-v1-release", "x64w/AutoHotkey.dll")])
    else {
        eprintln!("the dll of the release of the v1-H is not on this machine: the table is not checked");
        return;
    };
    let image = the_image(&path).expect("the image is read");
    assert!(image.is_dll());
    assert_eq!(image.library_name().as_deref(), Some("AutoHotkey.dll"));
    let held = the_export_table_of(&image).expect("the exports are read");
    assert_eq!(held.len(), 126);
    let added = the_table_of(THE_NAMES_THE_DLL_OF_THE_H1_ADDS);
    assert_eq!(added.len(), 35);
    for (name, ordinal) in &added {
        assert!(
            held.iter()
                .any(|(other, other_ordinal)| other == name && other_ordinal == ordinal),
            "{name} is not at the ordinal {ordinal} of the dll"
        );
    }
    // The dll carries the ninety-one names of the exe as well, at ordinals
    // of its own: the two tables are the same functions, and not the same
    // table.
    for function in THE_FUNCTIONS_OF_THE_H1 {
        for (name, _) in function.names {
            assert!(
                held.iter().any(|(other, _)| other == name),
                "{name} is not in the dll"
            );
        }
    }
}

#[test]
fn the_com_of_the_v2_is_in_the_binary_and_the_com_of_the_v1_is_not() {
    let Some(path) = the_binary(
        "AHK_H2",
        &[
            ("ahk-headless", "bin/h-v2/AutoHotkey.exe"),
            ("ahk_H-v2-headless", "bin/x64w/AutoHotkey.exe"),
        ],
    ) else {
        eprintln!("the binary of the v2-H is not on this machine: the GUIDs are not checked");
        return;
    };
    let bytes = std::fs::read(&path).expect("the file is read");
    let class = THE_CLASSES
        .iter()
        .find(|class| class.progid == "AutoHotkey2.Application")
        .expect("the class is in the table");
    let guid = the_bytes_of_a_guid(class.guid).expect("the GUID is read");
    assert!(
        !find_all(&bytes, &guid).is_empty(),
        "the sixteen bytes of {} are in the binary",
        class.guid
    );
    let (ascii, _) = the_bytes_of_a_text(class.progid);
    assert!(
        !find_all(&bytes, &ascii).is_empty(),
        "the ProgID {} is in the binary",
        class.progid
    );
    // The newer sources of the v2-H register another class, and the binary
    // measured does not carry it.
    let newer = THE_CLASSES
        .iter()
        .find(|class| class.progid == "AutoHotkey2.Script")
        .expect("the class is in the table");
    let newer_guid = the_bytes_of_a_guid(newer.guid).expect("the GUID is read");
    assert!(find_all(&bytes, &newer_guid).is_empty());
}

#[test]
fn the_exe_of_the_v1_carries_no_com_at_all() {
    let Some(path) = the_binary(
        "AHK_H1",
        &[
            ("ahk-headless", "bin/h-v1/AutoHotkey.exe"),
            ("ahk_H-v1-headless", "bin/x64w/AutoHotkey.exe"),
        ],
    ) else {
        eprintln!("the binary of the v1-H is not on this machine: the GUIDs are not checked");
        return;
    };
    let bytes = std::fs::read(&path).expect("the file is read");
    for class in THE_CLASSES.iter().filter(|class| class.progid.starts_with("AutoHotkey.")) {
        let guid = the_bytes_of_a_guid(class.guid).expect("the GUID is read");
        assert!(
            find_all(&bytes, &guid).is_empty(),
            "{} is not in an exe of the v1-H",
            class.guid
        );
        let (ascii, _) = the_bytes_of_a_text(class.progid);
        assert!(
            find_all(&bytes, &ascii).is_empty(),
            "{} is not in an exe of the v1-H",
            class.progid
        );
    }
}
