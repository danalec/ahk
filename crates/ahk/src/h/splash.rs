//! `SplashImage`: the window of an image, the command of the v1-H.
//!
//! Measured on the binary of the v1-H (`AutoHotkey.exe --headless
//! /ErrorStdOut`), with an image file that is not there:
//!
//! * the command has the shape of the `Progress` of the v1 --
//!   `Off|ImageFile, |Options, SubText, MainText, Title, Font, FutureUse` --
//!   and it takes any number of parameters: eight were probed and the
//!   script went on;
//! * every first parameter probed is taken: no parameter at all, a file
//!   that is not there, `Off`, `On`, `Show`, `Hide`, `AlwaysOnTop`,
//!   `NoHide`, and an option that is no option of the command. The
//!   `ErrorLevel` stays 0 and the script goes on;
//! * a number before a colon is the number of the window, and the numbers
//!   from 1 to 10 are taken: `10:file`, `1:file`, `2:Off`, `0x2:file`
//!   (hexadecimal), `off` and `  Off` all ran. A number out of that range
//!   stops the script with `Max window number is 10.` -- `20:file`,
//!   `0:file`, `11:file` and `11:Off` wrote it, and nothing after the
//!   command ran.
//!
//! **The tree shows no window.** The command is carried for its surface:
//! the note of the run says that no window is shown, and the letters of the
//! options are not read, because there is no window for them to change.

use alloc::format;
use alloc::string::ToString;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The most windows the command takes.
const THE_MOST_WINDOWS: u128 = 10;

/// The whole part of the number of the window the text before a colon asks
/// for, when it asks for one.
///
/// Measured on the binary of the v1-H: the whole text before the first
/// colon is the number, the whitespace around it is not part of it, and it
/// is a number when it is a `+`, digits with an optional fraction, or `0x`
/// with hexadecimal digits -- and nothing else. A `-` is no sign: `-1` and
/// `-20` were taken as the name of a file, and so were `20x`, `11abc`,
/// `12e1`, `1 2`, `+ 20`, `5+`, `0X2`, `0x1G`, `0x`, `abc` and the empty
/// text. The numbers of the measurements that are out of the ten are
/// `20.5`, `11.0`, `+20.5`, `.5`, `20.`, `0.5`, `0.999`, `+0x14`, `0xB`,
/// `0x10`, `0x0` and `99999999999999999999`.
///
/// The answer is the whole part of the number, because the command compares
/// that part with the range: `10.999` is the window 10 and `0.999` is the
/// window 0. A number too long for this tree is the largest one, which is
/// out of the range the way the twenty digits of the measurement are.
fn the_number_of_the_window(text: &str) -> Option<u128> {
    let text = text.trim();
    let text = text.strip_prefix('+').unwrap_or(text);
    if text.is_empty() {
        return None;
    }
    if let Some(hexadecimal) = text.strip_prefix("0x") {
        if hexadecimal.is_empty() || !hexadecimal.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        return Some(u128::from_str_radix(hexadecimal, 16).unwrap_or(u128::MAX));
    }
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (text, None),
    };
    if !whole.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    if let Some(fraction) = fraction
        && !fraction.chars().all(|character| character.is_ascii_digit())
    {
        return None;
    }
    let fraction_is_empty = match fraction {
        Some(fraction) => fraction.is_empty(),
        None => true,
    };
    if whole.is_empty() && fraction_is_empty {
        return None;
    }
    if whole.is_empty() {
        return Some(0);
    }
    Some(whole.parse::<u128>().unwrap_or(u128::MAX))
}

/// Whether the text in the place of the file takes the box away.
///
/// The shape is the one of the `Progress`: `Off` and `Show` in the place of
/// the file take the box away, and the whitespace in front of them is not
/// part of the name -- `off` and `  Off` were probed and the script went
/// on. Every other text is the name of an image file.
fn takes_the_box_away(file: &str) -> bool {
    let file = file.trim_start();
    file.eq_ignore_ascii_case("off") || file.eq_ignore_ascii_case("show")
}

/// `SplashImage, Off|ImageFile, Options, SubText, MainText, Title, Font,
/// FutureUse`: the window of an image.
///
/// The tree shows no window, and the note of the run says so; the
/// `ErrorLevel` stays 0 and the script goes on. A number of a window out of
/// the ten is the one refusal, and it stops the script the way the binary
/// of the v1-H does.
pub(crate) fn splash_image(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let (prefix, file) = match first.split_once(':') {
        Some((prefix, file)) => (Some(prefix), file),
        None => (None, first.as_str()),
    };
    if let Some(prefix) = prefix
        && let Some(number) = the_number_of_the_window(prefix)
        && !(1..=THE_MOST_WINDOWS).contains(&number)
    {
        return Err(RuntimeError {
            message: "Max window number is 10.".to_string(),
            line,
        });
    }
    if takes_the_box_away(file) {
        rt.note("the SplashImage takes the box away, and this tree shows no window.");
    } else if file.is_empty() {
        rt.note("this tree shows no window for the SplashImage, which named no image.");
    } else {
        rt.note(format!(
            "this tree shows no window for the SplashImage of {file}."
        ));
    }
    Ok(Value::Text("".into()))
}

/// `SplashImage(aImageFile, aOptions := "", aSubText := "", aMainText := "",
/// aTitle := "", aFontName := "")`: the function of the library of the
/// resources of the v2-H (`*LIB\SPLASHIMAGE.AHK`).
///
/// **Measured on the release of the v2-H** (the probes are in
/// `scripts/contract-close-probes`, and every one of them ran through
/// `scripts/h5-threads-probes/launcher.py` with `violations=0`):
///
/// * the name reads as a `Func`, and the command form `SplashImage, On` is
///   refused at the load with "Function calls require a space or "(".  Use
///   comma only between parameters.";
/// * a call with no parameter fails at the run with "Missing a required
///   parameter." and a call with seven -- one more than the six of the
///   definition -- with "Too many parameters passed to function.";
/// * **a call with one to six parameters fails at the run** with "This
///   variable has not been assigned a value.": the library reads
///   `SplashImage_Struct` in the initializer of its statics, and the release
///   never assigns it, which the load of the library says ("This variable
///   appears to never be assigned a value. Specifically: local
///   SplashImage_Struct"). `Off`, `Show`, a file that is not there, the
///   letters of the options `abcFMprtwhxyz` and a letter that is no option
///   of the page all fail the same way, before the library reads the first
///   parameter.
///
/// The tree carries the name and the answers of the release: it does not
/// carry the library of the resources, and the call answers the failure the
/// release answers. The `What` of the failure of the tree is the name of the
/// built-in, its `Extra` is empty and its `File` is the script; the release
/// answers an empty `What`, the `Extra` `local SplashImage_Struct` and the
/// `File` `*LIB\SPLASHIMAGE.AHK`.
pub(crate) fn splash_image_of_the_h2(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let message = match values.len() {
        0 => "Missing a required parameter.",
        1..=6 => "This variable has not been assigned a value.",
        _ => "Too many parameters passed to function.",
    };
    Err(RuntimeError {
        message: message.to_string(),
        line,
    })
}
