//! The `WinApi` of the AHK_H: a name that is no function of the script
//! and no function of the dialect is a function of the machine when the
//! table has it -- `IsWindowVisible(hwnd)` is the call of the function of
//! `user32`, with the types the table gives it.
//!
//! The table is `reference/winapi.tsv`, read out of the page `WinApi` of
//! the two CHM by `scripts/gen-winapi-table.py`. It is in the program as
//! it is (175 KB of text): the tree has no decompressor of its own, and
//! the table is read only when a name is not found -- a linear scan of
//! the rows for one name, once per name, because the function the scan
//! makes is kept with the functions of the script afterwards.
//!
//! A name the dialect has already (`Send`, `Sleep`, ...) is in the table
//! with an underscore at the end, the way the page says -- `Send_`,
//! `Sleep_`, `SendMessage_` -- and the plain name is not in it at all: a
//! script that writes `SendMessage` means the one of the dialect. The
//! underscore is the name of the function for the script; the function of
//! the library has the name without it.
//!
//! The lookup of a symbol of a library tells the case apart, so the
//! target is spelled the way the table spells it, whatever the case the
//! script wrote.

/// The rows of the table: `@dll` opens a block, and a row is a name, a
/// tab and the letters.
const THE_TABLE: &str = include_str!("../../reference/winapi.tsv");

/// The row of the table for a name: the DLL without its extension, the
/// name of the function in the library, and the letters (the last one is
/// the type of the answer).
pub(crate) fn the_row_of(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let mut dll = "";
    for line in THE_TABLE.lines() {
        if let Some(heading) = line.strip_prefix('@') {
            dll = heading.strip_suffix(".dll").unwrap_or(heading);
            continue;
        }
        let Some((function, letters)) = line.split_once('\t') else {
            continue;
        };
        if function.eq_ignore_ascii_case(name) {
            // The names that conflict with a name of the dialect carry the
            // underscore for the script, and the library has the name
            // without it (`SendMessage_` is the `SendMessage` of `user32`).
            let in_the_library = function.strip_suffix('_').unwrap_or(function);
            return Some((dll, in_the_library, letters));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_of_a_name_names_the_dll_the_name_and_the_letters() {
        assert_eq!(the_row_of("IsWindowVisible"), Some(("user32", "IsWindowVisible", "ti")));
        assert_eq!(the_row_of("iswindowvisible"), Some(("user32", "IsWindowVisible", "ti")));
        assert_eq!(the_row_of("GetCommandLine"), Some(("kernel32", "GetCommandLine", "s")));
        // The names the page gives with the underscore are the only ones in
        // the table, and the library knows them without it.
        assert_eq!(the_row_of("SendMessage_"), Some(("user32", "SendMessage", "tuiututt")));
        assert_eq!(the_row_of("Sleep_"), Some(("kernel32", "Sleep", "uii")));
        assert_eq!(the_row_of("SendMessage"), None);
        assert_eq!(the_row_of("NoSuchFunction"), None);
    }

    #[test]
    fn every_row_of_the_table_is_read() {
        let mut rows = 0;
        let mut with_the_underscore = 0;
        for line in THE_TABLE.lines() {
            if let Some(heading) = line.strip_prefix('@') {
                assert!(heading.ends_with(".dll"), "{heading}");
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (function, letters) = line.split_once('\t').expect("a name, a tab and the letters");
            assert!(!function.is_empty() && !letters.is_empty(), "{line}");
            assert!(crate::h::native::TheDefinition::of_the_winapi(letters).is_ok(), "{line}");
            rows += 1;
            with_the_underscore += function.ends_with('_') as usize;
        }
        // The nine names the page says conflict with a name of the
        // dialect, and the count the generator wrote.
        assert_eq!(with_the_underscore, 9);
        assert_eq!(rows, 7173);
    }
}
