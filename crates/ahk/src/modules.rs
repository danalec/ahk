//! The names of the modules a run has loaded.
//!
//! The runner finds module files and reads them, and hands the source to
//! the runtime. The parser needs to know which prefixes are modules before
//! it reads a script: a name written `Mod.Func` is a reference to the
//! function `Func` of the module `Mod`, and not a method of an object.
//!
//! The registry is set by the runner before the parse, in the same turn as
//! every run of this tree: the tree runs one script at a time. The runtime
//! owns the source of each module and the names it declares.

use alloc::string::{String, ToString};
#[cfg(feature = "std")]
use alloc::vec::Vec;
#[cfg(feature = "std")]
use core::sync::atomic::{AtomicBool, Ordering};

#[cfg(feature = "std")]
static NAMES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
#[cfg(feature = "std")]
static ANY: AtomicBool = AtomicBool::new(false);

/// Register the name of a module the runner read from disk.
#[cfg(feature = "std")]
pub fn register(name: &str) {
    let mut names = NAMES.lock().unwrap_or_else(|held| held.into_inner());
    let key = name.to_ascii_lowercase();
    if !names.iter().any(|held| held == &key) {
        names.push(key);
    }
    ANY.store(true, Ordering::Release);
}

/// The build without the standard library has no registry: it carries the
/// parser of a module reference and not a runner, and `carries` answers the
/// no of a tree that loaded none.
#[cfg(not(feature = "std"))]
pub fn register(_name: &str) {}

/// Forget the modules of a run, so that a test that runs another script
/// does not see the names of the one before it.
#[cfg(feature = "std")]
pub fn clear() {
    let mut names = NAMES.lock().unwrap_or_else(|held| held.into_inner());
    names.clear();
    ANY.store(false, Ordering::Release);
}

#[cfg(not(feature = "std"))]
pub fn clear() {}

/// The path and the bound name of an `#Import "file:mod"` (alpha.24).
///
/// Measured on the source of v2.1-alpha.39 (`source/script_module.cpp`,
/// `ParseImportDirective`): the colon is the last non-word character, so a
/// drive letter at the front of a Windows path is not taken for it. When
/// there is no name after the colon, the file is bound under its own name.
pub fn the_file_and_the_module_of(text: &str) -> (String, Option<String>) {
    let bytes = text.as_bytes();
    if let Some(at) = (1..bytes.len()).rev().find(|at| {
        bytes[*at] == b':'
            && *at + 1 < bytes.len()
            && bytes[*at + 1..]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    }) {
        return (
            text[..at].to_string(),
            Some(text[at + 1..].to_string()),
        );
    }
    (text.to_string(), None)
}

/// The name that a module reference binds.
///
/// WHY: the reference is a name or a path, and the name that it binds is
/// the one after the last colon when there is one, and the name of the
/// file -- without its folder and without its extension -- when there is
/// not.
///
/// Measured on the source of v2.1-alpha.39 (`source/script_module.cpp`,
/// `ParseImportDirective`): a file that is imported without a name is
/// bound under the name of the file, and the name that a module declares
/// with `#Module` is the name that the scripts of the module import.
pub fn the_name_of_a_module(text: &str) -> String {
    let (file, from_colon) = the_file_and_the_module_of(text);
    match from_colon {
        Some(name) => name,
        None => {
            // The name of the file without its folder and without its
            // extension. The crate has no `std`, and the name of a file is
            // two cuts of a text.
            let leaf = file.rsplit(['/', '\\']).next().unwrap_or_default();
            match leaf.rsplit_once('.') {
                Some((stem, _)) if !stem.is_empty() => stem.to_string(),
                _ => leaf.to_string(),
            }
        }
    }
}

/// Whether a name is the prefix of a module the runner loaded.
#[cfg(feature = "std")]
pub fn carries(name: &str) -> bool {
    if !ANY.load(Ordering::Acquire) {
        return false;
    }
    let key = name.to_ascii_lowercase();
    NAMES
        .lock()
        .unwrap_or_else(|held| held.into_inner())
        .iter()
        .any(|held| held == &key)
}

#[cfg(not(feature = "std"))]
pub fn carries(_name: &str) -> bool {
    false
}

/// Run `f` while `name` is temporarily hidden from the active module registry,
/// so parsing module `name`'s own source does not treat `name.Member` (such as
/// a class with the same name as the module) as an external module reference.
#[cfg(feature = "std")]
pub fn without_module<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let key = name.to_ascii_lowercase();
    let removed = {
        let mut names = NAMES.lock().unwrap_or_else(|held| held.into_inner());
        if let Some(pos) = names.iter().position(|held| held == &key) {
            names.remove(pos);
            ANY.store(!names.is_empty(), Ordering::Release);
            true
        } else {
            false
        }
    };
    let result = f();
    if removed {
        register(&key);
    }
    result
}

#[cfg(not(feature = "std"))]
pub fn without_module<T>(_name: &str, f: impl FnOnce() -> T) -> T {
    f()
}

#[cfg(test)]
mod tests {
    use super::{carries, clear, register, the_file_and_the_module_of};

    #[test]
    fn the_file_form_binds_the_name_after_the_last_colon() {
        assert_eq!(
            the_file_and_the_module_of("helpers.ahk:mod"),
            ("helpers.ahk".into(), Some("mod".into()))
        );
        assert_eq!(
            the_file_and_the_module_of(r"C:\scripts\helpers.ahk:mod"),
            (r"C:\scripts\helpers.ahk".into(), Some("mod".into()))
        );
        assert_eq!(
            the_file_and_the_module_of("helpers.ahk"),
            ("helpers.ahk".into(), None)
        );
    }

    #[test]
    fn a_registered_prefix_is_a_module_and_a_cleared_one_is_not() {
        clear();
        register("MyMod");
        assert!(carries("mymod"));
        assert!(carries("MYMOD"));
        assert!(!carries("Other"));
        clear();
        assert!(!carries("MyMod"));
    }
}
