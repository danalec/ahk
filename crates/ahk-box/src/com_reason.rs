//! The words of the machine for the failures of the COM.
//!
//! The COM answers with a number, and the number has a text in the table of
//! the machine. The desktop of Windows turns the number into that text, and
//! the bridge of the guest of Linux turns the number that the guest gave
//! into the same text, so that a script sees the same answer on the two
//! hosts.

/// The reason of a failure of the COM.
///
/// The COM answers with a number, and the number has a text in the table
/// of the machine.
///
/// The numbers are of the SDK of the machine (`winerror.h` and
/// `combaseapi.h`), measured on the machine of the tree.
pub fn the_reason_of(answer: i32) -> String {
    match answer {
        // 0x8007000E -- E_OUTOFMEMORY.
        -2147024882 => "the machine ran out of memory.".to_string(),
        // 0x80040154 -- REGDB_E_CLASSNOTREG: the machine has no class
        // of that name, or the class does not serve the shape that was
        // asked for. The tree carried this number for a long time
        // because of a byte swapped in the number of the class of the
        // picker of the files (measured on the machine of the tree).
        -2147221164 => "the machine has no class of that name.".to_string(),
        // 0x800401F0 -- CO_E_NOTINITIALIZED: the thread holds no
        // apartment of the COM. This was the first refusal of the tree,
        // and it was of the tree: the apartment was taken once for the
        // whole program, and the thread that made the object was another
        // one. The apartment belongs to the thread (measured on the
        // machine of the tree).
        -2147221008 => "the COM of this thread has not been initialized.".to_string(),
        // 0x80070005 -- E_ACCESSDENIED.
        -2147024891 => "the machine refused the access.".to_string(),
        // 0x80070057 -- E_INVALIDARG.
        -2147024809 => "the machine refused the argument.".to_string(),
        // 0x8007000C -- the data of the answer is not good.
        -2147024884 => "the machine answered with bad data.".to_string(),
        // 0x80004002 -- E_NOINTERFACE: the class is there and does not
        // have the shape that was asked for.
        -2147467262 => "the class does not have the shape that was asked for.".to_string(),
        // 0x80004005 -- E_FAIL: the class refused to be made.
        -2147467259 => "the class refused to be made.".to_string(),
        // 0x8007007E -- ERROR_MOD_NOT_FOUND: the library of the class is
        // not there.
        -2147024770 => "the library of the class is not there.".to_string(),
        // 0x800700C1 -- ERROR_BAD_EXE_FORMAT: the library of the class is
        // of another architecture than the program.
        -2147024703 => "the library of the class is of another architecture.".to_string(),
        // 0x80010106 -- RPC_E_CHANGED_MODE: the apartment of the thread
        // is of another kind than the one that was asked for.
        -2147417850 => "the apartment of this thread is of another kind.".to_string(),
        // 0x800704C7 -- ERROR_CANCELLED: the user closed the dialog of
        // the machine. It is not a failure of the COM: it is the answer
        // of a window that the user closed.
        -2147023673 => "the user closed the dialog.".to_string(),
        _ => format!(
            "the COM of the machine refused with the number {answer} ({:#x}).",
            answer as u32
        ),
    }
}

/// The word of the machine for a failure of the COM.
///
/// The v2 writes the number of the failure and the word of the machine
/// for it, and the tree writes the same thing so that the script sees
/// the same answer.
///
/// Measured on the machine of the tree: the word of the
/// machine is the one of `FormatMessage` -- 0x80070057 is "The parameter
/// is incorrect." and 0x80040154 is "Class not registered".
pub fn the_message_of(answer: i32) -> String {
    let number = answer as u32;
    let word = match number {
        0x8007_0057 => "The parameter is incorrect.",
        0x8004_01F3 => "Invalid class string",
        0x8004_0154 => "Class not registered",
        0x8004_01F0 => "CoInitialize has not been called.",
        0x8000_4002 => "No such interface supported",
        0x8007_0005 => "Access is denied.",
        0x8004_01FD => "Object is not connected to server",
        0x8004_0111 => "ClassFactory cannot supply requested class",
        0x8002_802B => "Element not found.",
        _ => return the_reason_of(answer),
    };
    format!("(0x{number:08X}) {word}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_of_a_refusal_is_known() {
        // The table of the reasons is of the SDK of the machine: every
        // number of it has a text, and the text is never empty.
        for number in [
            -2147024882, // 0x8007000E
            -2147221164, // 0x80040154
            -2147221008, // 0x800401F0
            -2147024891, // 0x80070005
            -2147024809, // 0x80070057
            -2147024884, // 0x8007000C
            -2147467262, // 0x80004002
            -2147467259, // 0x80004005
            -2147024770, // 0x8007007E
            -2147024703, // 0x800700C1
            -2147417850, // 0x80010106
        ] {
            let reason = the_reason_of(number);
            assert!(!reason.is_empty(), "the number {number} has no reason");
            assert!(
                !reason.contains("refused with the number"),
                "the number {number} is not in the table of the reasons"
            );
        }
    }

    #[test]
    fn the_reason_of_an_unknown_number_says_the_number() {
        let reason = the_reason_of(-1);
        assert!(reason.contains("0xffffffff"), "the reason is {reason}");
    }

    #[test]
    fn the_message_of_a_number_of_the_machine_is_the_number_and_the_word() {
        assert_eq!(
            the_message_of(-2147024809),
            "(0x80070057) The parameter is incorrect."
        );
        // The numbers of the dispatch are not in the table of the words:
        // they fall to the reason, which names the number.
        assert_eq!(
            the_message_of(-2147352570),
            "the COM of the machine refused with the number -2147352570 (0x80020006)."
        );
    }
}
