//! The AppleScript of the object model of a Mac.
//!
//! The object model of a session of macOS is the one of AppleScript: an
//! application is an object, its members are its properties and its methods,
//! and they are asked of it with a `tell application "X" to ...`. The tree
//! renders the member of the script as that line of AppleScript, the way it
//! renders the member of the bus of Linux as the call of `busctl`, and the
//! script is run by the machine.
//!
//! WHY `NSAppleScript` and not `osascript`: the dialogs of the session are
//! asked with `osascript`, which is a program of the system and starts a
//! process for every question. The object model is asked often -- a script
//! reads a property of an application in a loop -- and the class of the
//! Foundation runs the script in the process of the runner, with the same
//! permission of the Automation that the person gave to it.
//!
//! The shape of the script is pure: it is written and read by the suite on
//! every host, and not only on the one CI job that is a Mac.

use ahk::desktop::{ComAnswer, ComValue, MemberWhat};

use super::tools::the_applescript_string;

/// The name of an application, as a literal of AppleScript.
///
/// WHY the quotes: the name of an application is a text, and a text of
/// AppleScript is written between quotes. The quote and the backslash are
/// the two characters a literal cannot hold as they are.
pub fn the_applescript_name(name: &str) -> String {
    the_applescript_string(name)
}

/// The value of a member, as a literal of AppleScript.
pub fn the_applescript_value(value: &ComValue) -> String {
    match value {
        ComValue::Text(text) => the_applescript_name(text),
        ComValue::Number(number) => {
            if number.is_finite() {
                number.to_string()
            } else {
                "0".to_string()
            }
        }
        ComValue::Pointer(pointer) => pointer.to_string(),
    }
}

/// The script of a member of an application.
///
/// The three members of v2 are three lines of AppleScript: a property is
/// read with a `get`, a property is written with a `set`, and a method is
/// called with its name and its arguments.
pub fn the_script_of_the_member(
    application: &str,
    what: MemberWhat,
    name: &str,
    arguments: &[ComValue],
) -> String {
    the_script_of_the_member_targeted(application, None, what, name, arguments)
}

/// The script of a member of an application, optionally scoped to an AppleScript
/// sub-target (set via `ComObjQuery(obj, target)` such as `"front window"` or
/// `"document 1"`). GUID-shaped interface strings (`{...}`) or strings matching
/// the application name target the application directly.
pub fn the_script_of_the_member_targeted(
    application: &str,
    target: Option<&str>,
    what: MemberWhat,
    name: &str,
    arguments: &[ComValue],
) -> String {
    let sub_target = target.map(str::trim).filter(|t| {
        !t.is_empty()
            && !t.eq_ignore_ascii_case(application)
            && !(t.starts_with('{') && t.ends_with('}'))
    });
    let tell = match sub_target {
        Some(sub) => format!(
            "tell application {} to tell {} to ",
            the_applescript_name(application),
            sub
        ),
        None => format!(
            "tell application {} to ",
            the_applescript_name(application)
        ),
    };
    match what {
        MemberWhat::Get => format!("{tell}get {name}"),
        MemberWhat::Set => {
            let value = arguments
                .first()
                .map(the_applescript_value)
                .unwrap_or_else(|| "\"\"".to_string());
            format!("{tell}set {name} to {value}")
        }
        MemberWhat::Call => {
            let given = arguments
                .iter()
                .map(the_applescript_value)
                .collect::<Vec<String>>()
                .join(", ");
            if given.is_empty() {
                format!("{tell}{name}")
            } else {
                format!("{tell}{name}({given})")
            }
        }
    }
}

/// The answer of the machine to a script, in the shape of the COM.
///
/// A script of AppleScript answers a text, and a number of it is a number
/// and not a text: the property of an application that is a number is
/// answered as the number it is.
pub fn the_answer_of_the_script(text: &str) -> ComAnswer {
    let trimmed = text.trim();
    if let Ok(number) = trimmed.parse::<f64>()
        && number.is_finite()
    {
        return ComAnswer::Number(number);
    }
    ComAnswer::Text(text.to_string())
}

/// The calls of the runtime of Objective-C, and the small safe wrappers
/// around them.
///
/// WHY one seam: every `unsafe` of the runtime of Objective-C lives here,
/// so that the shape of the script above is read and tested without a Mac.
#[cfg(target_os = "macos")]
mod objc {
    use std::ffi::{CStr, c_char, c_void};

    use crate::macos::ffi as f;

    /// A message of the runtime of Objective-C with no argument.
    pub type Send = unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void;
    /// A message of the runtime of Objective-C with one argument.
    pub type SendOne = unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> *mut c_void;

    /// The dispatch of the runtime, with the signature of each message.
    pub fn the_dispatch() -> (Send, SendOne) {
        // SAFETY: the dispatch of the runtime has no signature of its own,
        // and every call goes through the signature of the method it makes.
        unsafe {
            let dispatch: unsafe extern "C" fn() = f::objc_msgSend;
            (
                std::mem::transmute::<unsafe extern "C" fn(), Send>(dispatch),
                std::mem::transmute::<unsafe extern "C" fn(), SendOne>(dispatch),
            )
        }
    }

    /// The class of a name, and the reason when the runtime has none.
    pub fn the_class(name: &'static CStr) -> Result<*mut c_void, String> {
        // SAFETY: the name is a C string that lives for the whole call.
        let class = unsafe { f::objc_getClass(name.as_ptr()) };
        if class.is_null() {
            return Err(format!(
                "the runtime of the machine has no class named {:?}",
                name.to_string_lossy()
            ));
        }
        Ok(class)
    }

    /// The selector of a name.
    pub fn the_selector(name: &'static CStr) -> *const c_void {
        // SAFETY: the name is a C string that lives for the whole call, and
        // the selector of the runtime is never freed.
        unsafe { f::sel_registerName(name.as_ptr()) }
    }

    /// A string of the Foundation, made of a text of Rust.
    pub fn the_string(text: &std::ffi::CStr, send: Send, send_one: SendOne) -> Option<*mut c_void> {
        // SAFETY: the class of the string is asked of the runtime, and the
        // string is made of the bytes of the text.
        let string = unsafe {
            send_one(
                send(the_class(c"NSString").ok()?, the_selector(c"alloc")),
                the_selector(c"initWithUTF8String:"),
                text.as_ptr() as *mut c_void,
            )
        };
        if string.is_null() {
            None
        } else {
            Some(string)
        }
    }

    /// The text of a string of the Foundation, when it is one.
    pub fn the_text_of(object: *mut c_void, send: Send) -> Option<String> {
        if object.is_null() {
            return None;
        }
        // SAFETY: the object is a string of the Foundation, and the selector
        // of `UTF8String` takes no argument.
        let bytes = unsafe { send(object, the_selector(c"UTF8String")) } as *const c_char;
        if bytes.is_null() {
            return None;
        }
        // SAFETY: the bytes are the C string of the Foundation, and they
        // live as long as the object.
        Some(unsafe { CStr::from_ptr(bytes) }.to_string_lossy().into_owned())
    }
}

/// The script, run by the machine of the session.
#[cfg(target_os = "macos")]
pub fn the_script_is_run(script: &str) -> Result<String, String> {
    use std::ffi::{CString, c_void};

    let source =
        CString::new(script).map_err(|error| format!("the script of AppleScript is not a C string: {error}"))?;
    let (send, send_one) = objc::the_dispatch();
    unsafe {
        // The pool holds what the runtime of Objective-C makes on its own.
        let pool = send(
            objc::the_class(c"NSAutoreleasePool")?,
            objc::the_selector(c"new"),
        );
        let answer = (|| {
            let Some(text) = objc::the_string(&source, send, send_one) else {
                return Err("the Foundation did not take the script of AppleScript.".to_string());
            };
            let script_object = send_one(
                send(
                    objc::the_class(c"NSAppleScript")?,
                    objc::the_selector(c"alloc"),
                ),
                objc::the_selector(c"initWithSource:"),
                text,
            );
            send(text, objc::the_selector(c"release"));
            if script_object.is_null() {
                return Err("the Foundation did not make a script of AppleScript.".to_string());
            }
            // The error is a dictionary of the Foundation with the number and
            // the words of the failure in it.
            let mut error: *mut c_void = std::ptr::null_mut();
            // SAFETY: the script is alive and the error is a place to write.
            let result = send_one(
                script_object,
                objc::the_selector(c"executeAndReturnError:"),
                &mut error as *mut *mut c_void as *mut c_void,
            );
            let answer = if result.is_null() {
                Err(the_reason_of_the_error(error, send, send_one))
            } else {
                // SAFETY: the result is an event descriptor of the Foundation,
                // and `stringValue` takes no argument.
                let answer = send(result, objc::the_selector(c"stringValue"));
                Ok(objc::the_text_of(answer, send).unwrap_or_default())
            };
            send(script_object, objc::the_selector(c"release"));
            answer
        })();
        // The pool takes what the runtime of Objective-C made, and the
        // objects that the script made are released with it.
        send(pool, objc::the_selector(c"release"));
        answer
    }
}

/// The words of a failure of a script of AppleScript.
#[cfg(target_os = "macos")]
unsafe fn the_reason_of_the_error(
    error: *mut std::ffi::c_void,
    send: objc::Send,
    send_one: objc::SendOne,
) -> String {
    if error.is_null() {
        return "the script of AppleScript did not run, and it said no more.".to_string();
    }
    // The message of the failure is in the dictionary of the error under
    // `NSAppleScriptErrorMessage`.
    let Some(name) = objc::the_string(c"NSAppleScriptErrorMessage", send, send_one) else {
        return "the script of AppleScript failed, and it said no more.".to_string();
    };
    // SAFETY: the error is a dictionary of the Foundation and the name is a
    // string of it.
    let message = unsafe { send_one(error, objc::the_selector(c"objectForKey:"), name) };
    let text = objc::the_text_of(message, send);
    unsafe { send(name, objc::the_selector(c"release")) };
    match text {
        Some(text) if !text.is_empty() => format!("the script of AppleScript failed: {text}"),
        _ => "the script of AppleScript failed, and it said no more.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use ahk::desktop::{ComValue, MemberWhat};

    use super::{
        the_answer_of_the_script, the_applescript_name, the_applescript_value,
        the_script_of_the_member,
    };

    /// The name of an application is a literal, and the two characters a
    /// literal cannot hold are written after a backslash.
    #[test]
    fn the_name_of_an_application_is_a_literal() {
        assert_eq!(the_applescript_name("Finder"), "\"Finder\"");
        assert_eq!(the_applescript_name("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(the_applescript_name("a\\b"), "\"a\\\\b\"");
    }

    /// The three members of v2 are three lines of AppleScript.
    #[test]
    fn the_members_are_lines_of_applescript() {
        assert_eq!(
            the_script_of_the_member("Finder", MemberWhat::Get, "name", &[]),
            "tell application \"Finder\" to get name"
        );
        assert_eq!(
            the_script_of_the_member(
                "Finder",
                MemberWhat::Set,
                "name",
                &[ComValue::Text("new".to_string())]
            ),
            "tell application \"Finder\" to set name to \"new\""
        );
        assert_eq!(
            the_script_of_the_member(
                "Finder",
                MemberWhat::Call,
                "open",
                &[ComValue::Text("/tmp/a".to_string())]
            ),
            "tell application \"Finder\" to open(\"/tmp/a\")"
        );
        assert_eq!(
            the_script_of_the_member("Finder", MemberWhat::Call, "activate", &[]),
            "tell application \"Finder\" to activate"
        );
        assert_eq!(
            super::the_script_of_the_member_targeted(
                "Finder",
                Some("front window"),
                MemberWhat::Get,
                "name",
                &[]
            ),
            "tell application \"Finder\" to tell front window to get name"
        );
        // COM GUID interface queries target the application directly.
        assert_eq!(
            super::the_script_of_the_member_targeted(
                "Finder",
                Some("{00020400-0000-0000-C000-000000000046}"),
                MemberWhat::Get,
                "name",
                &[]
            ),
            "tell application \"Finder\" to get name"
        );
    }

    /// The value of a member is a literal of the kind of it.
    #[test]
    fn the_value_of_a_member_is_a_literal() {
        assert_eq!(
            the_applescript_value(&ComValue::Text("a".to_string())),
            "\"a\""
        );
        assert_eq!(the_applescript_value(&ComValue::Number(42.0)), "42");
        assert_eq!(the_applescript_value(&ComValue::Pointer(7)), "7");
    }

    /// The answer of the machine is a number when the script answers one.
    #[test]
    fn the_answer_is_a_number_when_it_is_one() {
        assert_eq!(
            the_answer_of_the_script("42"),
            ahk::desktop::ComAnswer::Number(42.0)
        );
        assert_eq!(
            the_answer_of_the_script("a text"),
            ahk::desktop::ComAnswer::Text("a text".to_string())
        );
        assert_eq!(
            the_answer_of_the_script(""),
            ahk::desktop::ComAnswer::Text(String::new())
        );
    }
}
