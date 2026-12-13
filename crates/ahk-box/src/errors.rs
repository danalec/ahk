//! The error of the machine, the way the machine keeps it.
//!
//! Windows has a thread that keeps the code of the last error of the
//! machine, and the v2 reads it (`A_LastError`) and writes it. A machine of
//! Unix has the same thing under another name: the `errno` of the thread,
//! which the C library sets when a call fails and that the next call of
//! the script reads.
//!
//! Measured on the binary of v2.0.33: the `OSError(87)` answers "(87)
//! The parameter is incorrect." -- the code of the error in front of the
//! text of it. The text of a machine of Unix is the one of the C library,
//! and the shape of the answer is the same.

/// The number of the last error of the thread.
///
/// The number is the one that the last call that failed left behind, and
/// zero when no call of the thread has failed.
#[cfg(unix)]
pub fn last_error() -> i64 {
    match std::io::Error::last_os_error().raw_os_error() {
        Some(code) => code as i64,
        None => 0,
    }
}

/// The number of the last error of the thread.
#[cfg(windows)]
pub fn last_error() -> i64 {
    unsafe { windows_sys::Win32::Foundation::GetLastError() as i64 }
}

/// The number of the last error of the thread.
///
/// A machine that has no error of its own answers zero: there is no error
/// to read, and the zero is the answer of a machine that has none.
#[cfg(not(any(unix, windows)))]
pub fn last_error() -> i64 {
    0
}

/// The error of the thread is told, and it is the one that the next call
/// of the script sees.
///
/// The `errno` of the thread is a place of the C library, and the tree
/// writes it there.
#[cfg(unix)]
pub fn set_last_error(code: i64) {
    unsafe extern "C" {
        #[cfg(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "dragonfly",
        ))]
        #[link_name = "__error"]
        fn errno_location() -> *mut i32;

        #[cfg(any(target_os = "openbsd", target_os = "netbsd", target_os = "android"))]
        #[link_name = "__errno"]
        fn errno_location() -> *mut i32;

        #[cfg(not(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "dragonfly",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "android",
        )))]
        #[link_name = "__errno_location"]
        fn errno_location() -> *mut i32;
    }
    unsafe {
        *errno_location() = code as i32;
    }
}

/// The error of the thread is told, and it is the one that the next call
/// of the script sees.
#[cfg(windows)]
pub fn set_last_error(code: i64) {
    unsafe { windows_sys::Win32::Foundation::SetLastError(code as u32) };
}

/// The error of the thread is told, and it is the one that the next call
/// of the script sees.
///
/// A machine that has no error of its own has no place to write it: the
/// tree says so, and the script keeps the error it had.
#[cfg(not(any(unix, windows)))]
pub fn set_last_error(_code: i64) {}

/// The text that the machine says about the code of an error.
///
/// The code goes in front of the text, the way the v2 writes it: the
/// `OSError(22)` of a machine of Unix answers "(22) Invalid argument".
#[cfg(unix)]
pub fn the_text_of(code: i64) -> String {
    let text = std::io::Error::from_raw_os_error(code as i32).to_string();
    // The text of the C library comes with the code at the end of it, and
    // the answer carries the code in front.
    let text = text.split(" (os error").next().unwrap_or(&text);
    format!("({code}) {text}")
}

/// The text that the machine says about the code of an error.
///
/// The text of the machine of Windows is the one of its tables, and the
/// `FormatMessage` of the machine is the reader of it.
#[cfg(windows)]
pub fn the_text_of(code: i64) -> String {
    format!("({code}) {}", crate::windows::sys::the_message_of(code as u32))
}

/// The text that the machine says about the code of an error.
///
/// A machine that has no table of the errors of the machine has no text to
/// give: the code goes in front, and the tree says that the text is not
/// known here.
#[cfg(not(any(unix, windows)))]
pub fn the_text_of(code: i64) -> String {
    format!("({code}) this machine has no table of the errors of the machine.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn the_text_of_an_error_carries_the_code_in_front() {
        // Measured on the binary of v2.0.33: the `OSError(87)` answers
        // "(87) The parameter is incorrect." -- the code in front of the
        // text of it.
        assert_eq!(the_text_of(22), "(22) Invalid argument");
        assert_eq!(the_text_of(2), "(2) No such file or directory");
    }

    #[test]
    #[cfg(unix)]
    fn the_error_of_the_thread_is_the_one_that_is_told() {
        // A call that fails leaves the error of the machine behind, and
        // the tree reads it.
        let failure = std::fs::read_to_string("/the/file/that/is/not/there");
        assert!(failure.is_err());
        assert_ne!(last_error(), 0);
        set_last_error(2);
        assert_eq!(last_error(), 2);
    }

    #[test]
    fn the_code_of_the_error_goes_in_front_on_every_machine() {
        // The shape of the answer is the same on every machine: the code
        // of the error in front of the text of it.
        let text = the_text_of(2);
        assert!(text.starts_with("(2) "), "the text is {text}");
    }
}
