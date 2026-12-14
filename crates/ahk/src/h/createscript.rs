//! `CreateScript` of the AHK_H: the text of a script, the span of two labels
//! of the file of the script, and the text of a function of the script or of
//! a file it includes.
//!
//! **Measured on the two releases** (2026-12-06, through
//! `scripts/h5-threads-probes/launcher.py`; the probes are in
//! `scripts/h5-critical-probes`, and every run of this round answered
//! `violations=0`):
//!
//! - both releases answer the name as a function of a script -- `IsFunc` is 0
//!   on the v1-H and the read of the v2-H answers "Variable not found.", the
//!   library being loaded when the name is called -- and the call works;
//! - **a text** is answered with a line break after every line of it:
//!   `CreateScript("x := 1")` is `x := 1` and a line break (seven letters),
//!   two lines answer fourteen, a text that ends with a line break answers
//!   the same as the one that does not, and the empty text answers the empty
//!   text;
//! - **a span of two labels** (`Start:End`) is read from the file of the
//!   script and answers a line break and then the lines from the line of the
//!   first label to the line before the second one, each with a line break of
//!   its own -- the blank lines before the second label are in it, and an
//!   empty span answers the line of the first label alone. The names are
//!   matched without regard to the case (`start:end` answers the span of
//!   `Start:` and `End:`). A span whose labels are not both there, or whose
//!   second label comes before the first one, answers the **empty text on the
//!   v1-H and a line break on the v2-H**, and a span of two labels of an
//!   **included** file answers the same two ways: the labels of an included
//!   file are not read;
//! - **a function** (`TheFunc{}`) is read from the file of the script and
//!   from the files it includes, and answers a line break and then the lines
//!   of the function, from the line of its name to the line of the brace that
//!   closes it, followed by the blank lines that come after it. The end of
//!   the answer is the one of the gate: the v1-H answers a carriage return
//!   and a line break, and the v2-H answers two line breaks. When only blank
//!   lines come after the function -- it is the last thing of its file --
//!   both releases answer line breaks alone: four of them when the file ends
//!   with a line break and three when it does not. A function of an
//!   **included** file is answered by the v2-H the way a function of the
//!   script is, and by the v1-H with one line break in place of the carriage
//!   return and the line break (one shape measured: a function that a blank
//!   line follows). A function that is not there answers **a line break on
//!   the v1-H and throws `PCRE execution error.` on the v2-H**;
//! - **the parameters**: the v1-H takes two and refuses a third at the load
//!   with "Too many parameters passed to function.", and the v2-H takes three
//!   and refuses a fourth with the same text at the run; the path that is
//!   given does not change the file the span or the function is read from
//!   (the span of two labels of another file answers the way a span that is
//!   not there answers, and the function of another file throws on the v2-H),
//!   and the password does not change the answer. A call with no argument is
//!   refused at the load by the v1-H with "Too few parameters passed to
//!   function." and answers "Missing a required parameter." on the v2-H.
//!
//! **What the tree answers:** the same answers, out of the file of the script
//! (`A_ScriptFullPath`, the path the host gave) and out of the files it
//! includes. The tree refuses what the releases refuse with a text of their
//! own -- the number of the parameters and the missing first one -- and it
//! answers what they answer for a span or a function that is not there. The
//! shapes that were not measured are refused with the reason: the v1-H never
//! answers a function of an included file at the end of its file, and the
//! tree answers it the way the v2-H answers a function of the script at the
//! end of its file.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The reason of a script that has no file: the releases read the file of the
/// script.
const THE_REASON_OF_NO_FILE: &str = "measured on the two releases: `CreateScript` reads the file of the script for a span of two labels and for a function, and this run was given no file -- the script came from the standard input or from a host that named no path; the tree refuses the span and the function with this reason";

/// The reason of a file that the desktop cannot read.
const THE_REASON_OF_A_FILE_THAT_IS_NOT_READ: &str = "measured on the two releases: `CreateScript` reads the file of the script for a span of two labels and for a function, and the file of this script was not read; the tree refuses the span and the function with this reason";

/// The reason of a shape that was not measured on the releases.
const THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED: &str = "measured on the two releases: a function of an included file at the end of that file was not measured on the v1-H (the one shape that was measured is a function of an included file that a blank line follows, and the v1-H answers it with a line break where it answers a function of the script with a carriage return and a line break); the tree refuses this shape with this reason";

/// The text of a refusal of the number of the parameters, the way the
/// releases write it.
const TOO_MANY_PARAMETERS: &str = "Too many parameters passed to function.";

/// The text of a call with no argument on the v1-H, which refuses it at the
/// load.
const TOO_FEW_PARAMETERS: &str = "Too few parameters passed to function.";

/// The text of a call with no argument on the v2-H.
const A_REQUIRED_PARAMETER_IS_MISSING: &str = "Missing a required parameter.";

/// The text the v2-H throws for a function that is not there.
const THE_FUNCTION_IS_NOT_THERE_OF_THE_H2: &str = "PCRE execution error.";

/// The most files the tree reads for the functions of the includes of a
/// script: a file that includes itself, or two files that include each other,
/// stops there.
const THE_MOST_INCLUDES: usize = 32;

/// `CreateScript(Script, ScriptPath, Password)`.
pub(crate) fn create_script(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let the_v1 = rt.dialect().is_the_v1();
    // The v1-H takes two parameters and the v2-H takes three: a call with one
    // more is refused by both, the v1-H at the load and the v2-H at the run.
    let most = if the_v1 { 2 } else { 3 };
    if values.len() > most {
        return Err(RuntimeError {
            message: TOO_MANY_PARAMETERS.to_string(),
            line,
        });
    }
    // The first parameter is required in both releases.
    let asked = match values.first() {
        None | Some(Value::Unset) | Some(Value::Skipped) => {
            return Err(RuntimeError {
                message: if the_v1 {
                    TOO_FEW_PARAMETERS.to_string()
                } else {
                    A_REQUIRED_PARAMETER_IS_MISSING.to_string()
                },
                line,
            });
        }
        Some(value) => value.to_text(),
    };
    // The second and the third parameters -- the path and the password -- do
    // not change the answer: measured on both releases.
    if let Some(name) = the_name_of_a_function(&asked) {
        return the_text_of_a_function(rt, &name, the_v1, line);
    }
    if let Some((first, second)) = the_names_of_a_span(&asked) {
        return the_text_of_a_span(rt, &first, &second, the_v1, line);
    }
    Ok(Value::Text(the_text_of_a_script(&asked).into()))
}

/// The text of a script: every line of it with a line break of its own, and
/// the empty text for a text that has no line.
fn the_text_of_a_script(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    // A text that ends with a line break has no line after it.
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut answer = String::new();
    for line in lines {
        answer.push_str(line);
        answer.push('\n');
    }
    answer
}

/// The name of a function, when the text is `Name{}`.
fn the_name_of_a_function(text: &str) -> Option<String> {
    let name = text.strip_suffix("{}")?;
    if is_a_name(name) {
        Some(name.to_string())
    } else {
        None
    }
}

/// The two names of a span, when the text is `Name:Name`.
fn the_names_of_a_span(text: &str) -> Option<(String, String)> {
    let (first, second) = text.split_once(':')?;
    if is_a_name(first) && is_a_name(second) {
        Some((first.to_string(), second.to_string()))
    } else {
        None
    }
}

/// Whether the text is the name of a label or of a function.
fn is_a_name(text: &str) -> bool {
    let mut letters = text.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_alphanumeric() || letter == '_')
}

/// The lines of a file of the script, and whether the file ends with a line
/// break.
struct TheLinesOfAFile {
    /// The lines of the file, without the line breaks.
    lines: Vec<String>,
    /// The file ends with a line break.
    ends_with_a_break: bool,
}

/// Read the file of a path through the desktop of the run.
fn the_lines_of(rt: &mut Runtime<'_>, path: &str) -> Result<TheLinesOfAFile, String> {
    let bytes = rt
        .desktop()
        .read_the_bytes_of_a_file(path)
        .map_err(|reason| format!("{path}: {reason}"))?;
    let text = the_text_of_the_bytes(&bytes);
    Ok(the_lines_of_a_text(&text))
}

/// The lines of a text, and whether it ends with a line break.
fn the_lines_of_a_text(text: &str) -> TheLinesOfAFile {
    let ends_with_a_break = text.ends_with('\n');
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    // The line break at the end of the file is not a line of its own.
    if ends_with_a_break {
        lines.pop();
    }
    TheLinesOfAFile {
        lines,
        ends_with_a_break,
    }
}

/// The text of the bytes of a file: UTF-8, or UTF-16 when the file says so
/// with its mark.
fn the_text_of_the_bytes(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// The path of the file of the script, or the reason why there is none.
fn the_path_of_the_script(rt: &mut Runtime<'_>, line: u32) -> Result<String, RuntimeError> {
    match rt.script_path() {
        Some(path) if !path.is_empty() => Ok(path.to_string()),
        _ => Err(RuntimeError {
            message: THE_REASON_OF_NO_FILE.to_string(),
            line,
        }),
    }
}

/// The answer of a span of two labels that is not there: the empty text on
/// the v1-H and a line break on the v2-H.
fn the_answer_of_a_span_that_is_not_there(the_v1: bool) -> Value {
    Value::Text(if the_v1 { "" } else { "\n" }.into())
}

/// The text of the span of two labels of the file of the script.
fn the_text_of_a_span(
    rt: &mut Runtime<'_>,
    first: &str,
    second: &str,
    the_v1: bool,
    line: u32,
) -> Result<Value, RuntimeError> {
    let path = the_path_of_the_script(rt, line)?;
    let file = the_lines_of(rt, &path).map_err(|reason| RuntimeError {
        message: format!("{THE_REASON_OF_A_FILE_THAT_IS_NOT_READ}: {reason}"),
        line,
    })?;
    // The labels of an included file are not read: measured on both
    // releases.
    let Some(start) = the_line_of_a_label(&file.lines, first, 0) else {
        return Ok(the_answer_of_a_span_that_is_not_there(the_v1));
    };
    // The second label comes after the first one: `End:Start` answers the way
    // a span that is not there answers.
    let Some(end) = the_line_of_a_label(&file.lines, second, start + 1) else {
        return Ok(the_answer_of_a_span_that_is_not_there(the_v1));
    };
    let mut answer = String::from("\n");
    for text in &file.lines[start..end] {
        answer.push_str(text);
        answer.push('\n');
    }
    Ok(Value::Text(answer.into()))
}

/// The place of a label in the lines of a file, from a place of the file on.
fn the_line_of_a_label(lines: &[String], name: &str, from: usize) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, text)| is_the_label(text, name))
        .map(|(place, _)| place)
}

/// Whether a line of a file is the label of the name.
fn is_the_label(text: &str, name: &str) -> bool {
    let text = text.trim();
    match text.strip_suffix(':') {
        Some(bare) => !bare.is_empty() && !bare.contains(':') && bare.eq_ignore_ascii_case(name),
        None => false,
    }
}

/// The text of a function of the script or of a file it includes.
fn the_text_of_a_function(
    rt: &mut Runtime<'_>,
    name: &str,
    the_v1: bool,
    line: u32,
) -> Result<Value, RuntimeError> {
    let path = the_path_of_the_script(rt, line)?;
    let file = the_lines_of(rt, &path).map_err(|reason| RuntimeError {
        message: format!("{THE_REASON_OF_A_FILE_THAT_IS_NOT_READ}: {reason}"),
        line,
    })?;
    if let Some(text) = the_text_of_a_function_of_a_file(&file, name, the_v1, false, line)? {
        return Ok(Value::Text(text.into()));
    }
    // The functions of the files the script includes are read as well:
    // measured on both releases.
    let mut read: Vec<String> = Vec::new();
    let mut waiting: Vec<String> = the_includes_of(&file.lines, &path);
    while let Some(include) = waiting.pop() {
        if read.len() >= THE_MOST_INCLUDES || read.iter().any(|other| other == &include) {
            continue;
        }
        read.push(include.clone());
        let Ok(other) = the_lines_of(rt, &include) else {
            continue;
        };
        if let Some(text) = the_text_of_a_function_of_a_file(&other, name, the_v1, true, line)? {
            return Ok(Value::Text(text.into()));
        }
        for next in the_includes_of(&other.lines, &include) {
            waiting.push(next);
        }
    }
    // A function that is not there: the v1-H answers a line break and the
    // v2-H throws.
    if the_v1 {
        return Ok(Value::Text("\n".into()));
    }
    Err(RuntimeError {
        message: THE_FUNCTION_IS_NOT_THERE_OF_THE_H2.to_string(),
        line,
    })
}

/// The text of a function of one file; nothing when the file does not have
/// it.
fn the_text_of_a_function_of_a_file(
    file: &TheLinesOfAFile,
    name: &str,
    the_v1: bool,
    included: bool,
    line: u32,
) -> Result<Option<String>, RuntimeError> {
    let Some(start) = the_line_of_a_function(&file.lines, name) else {
        return Ok(None);
    };
    let Some(end) = the_line_of_the_brace_that_closes(&file.lines, start) else {
        return Ok(None);
    };
    // The blank lines that come after the function are a part of the answer.
    let mut after = end + 1;
    while after < file.lines.len() && file.lines[after].trim().is_empty() {
        after += 1;
    }
    let mut lines: Vec<&str> = file.lines[start..=end].iter().map(String::as_str).collect();
    lines.resize(lines.len() + (after - end - 1), "");
    let mut answer = String::from("\n");
    answer.push_str(&lines.join("\n"));
    if after < file.lines.len() {
        // A line that is not blank comes after the function: the end of the
        // answer is the one of the gate.
        if the_v1 {
            // The v1-H answers a function of an included file with a line
            // break alone (one shape measured).
            answer.push('\n');
            if !included {
                answer.insert(answer.len() - 1, '\r');
            }
        } else {
            answer.push_str("\n\n");
        }
        return Ok(Some(answer));
    }
    // The function is the last thing of its file: both releases answer line
    // breaks alone, four of them when the file ends with a line break and
    // three when it does not.
    if included && the_v1 {
        return Err(RuntimeError {
            message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
            line,
        });
    }
    let breaks = if file.ends_with_a_break { 4 } else { 3 };
    for _ in 0..breaks {
        answer.push('\n');
    }
    Ok(Some(answer))
}

/// The place of the line that defines the function of the name.
fn the_line_of_a_function(lines: &[String], name: &str) -> Option<usize> {
    lines.iter().position(|text| is_the_definition_of_a_function(text, name))
}

/// Whether a line of a file is the first line of the function of the name.
fn is_the_definition_of_a_function(text: &str, name: &str) -> bool {
    let text = text.trim_start();
    if text.len() <= name.len()
        || !text.is_char_boundary(name.len())
        || !text[..name.len()].eq_ignore_ascii_case(name)
    {
        return false;
    }
    let rest = text[name.len()..].trim_start();
    rest.starts_with('(')
}

/// The place of the line of the brace that closes the body of a function
/// that begins at a place of the file.
fn the_line_of_the_brace_that_closes(lines: &[String], start: usize) -> Option<usize> {
    let mut depth = 0i64;
    for (place, text) in lines.iter().enumerate().skip(start) {
        for letter in text.chars() {
            match letter {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(place);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// The paths of the files a file includes, the way the lines of the file
/// write them.
fn the_includes_of(lines: &[String], path: &str) -> Vec<String> {
    let mut includes = Vec::new();
    for text in lines {
        let trimmed = text.trim_start();
        let Some(rest) = the_rest_of_an_include(trimmed) else {
            continue;
        };
        let rest = rest.trim();
        // The mark of the comment of the v1 and the quotes of a path are not
        // a part of the path.
        let rest = match rest.split_once(';') {
            Some((path, _)) => path.trim(),
            None => rest,
        };
        let rest = rest.trim_matches('"');
        if rest.is_empty() {
            continue;
        }
        includes.push(the_path_beside(path, rest));
    }
    includes
}

/// The rest of a line that is an `#Include` or an `#IncludeAgain`.
fn the_rest_of_an_include(text: &str) -> Option<&str> {
    for name in ["#includeagain", "#include"] {
        if text.len() > name.len()
            && text.is_char_boundary(name.len())
            && text[..name.len()].eq_ignore_ascii_case(name)
        {
            return Some(&text[name.len()..]);
        }
    }
    None
}

/// The path of an include beside the file that includes it, when the include
/// is not an absolute path.
fn the_path_beside(path: &str, include: &str) -> String {
    let absolute = include.starts_with('\\')
        || include.starts_with('/')
        || (include.len() > 1 && include.as_bytes()[1] == b':');
    if absolute {
        return include.to_string();
    }
    let cut = path
        .rfind(['\\', '/'])
        .map(|place| place + 1)
        .unwrap_or(0);
    format!("{}{include}", &path[..cut])
}
