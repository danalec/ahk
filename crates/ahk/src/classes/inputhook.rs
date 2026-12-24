//! The `InputHook` class of v2 / v2.1.
//!
//! When the active `Desktop` supports a live input hook
//! (`Keyboard::supports_input_hook() == true`), `InputHook(Options?, EndKeys?,
//! MatchList?)` constructs a full input capture hook with all 23 v2/v2.1
//! properties and methods (`Start`, `Stop`, `Wait`, `KeyOpt`, `OnChar`,
//! `OnKeyDown`, `OnKeyUp`, `OnEnd`, `Input`, `EndReason`, `EndKey`, `EndMods`,
//! `Match`, `InProgress`, `Timeout`, `BackspaceIsUndo`, `CaseSensitive`,
//! `FindAnywhere`, `MinSendLevel`, `NotifyNonText`, `VisibleText`,
//! `VisibleNonText`).
//!
//! When the desktop has no input hook, v2 keeps its standard refusal so
//! headless tests observe the expected error, while `ks`/`v1` still construct
//! the settings object carrying the 8 `ks` extension properties.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::desktop::InputHookEvent;
use crate::runtime::{Detail, Runtime, RuntimeError, RuntimeFailure, TypeName, Value};

/// The names of the `InputHook` class, read out of the binary.
///
/// Measured on the binary of v2.0.19: the table of the
/// class is at 0x00125170, with a stride of forty bytes, and it holds
/// twenty-three names. The property with a setter is in it twice, the
/// getter and the setter.
pub(crate) const NAMES: [&str; 23] = [
    "__new",
    "backspaceisundo",
    "casesensitive",
    "endkey",
    "endmods",
    "endreason",
    "findanywhere",
    "inprogress",
    "input",
    "keyopt",
    "match",
    "minsendlevel",
    "notifynontext",
    "onchar",
    "onend",
    "onkeydown",
    "onkeyup",
    "start",
    "stop",
    "timeout",
    "visiblenontext",
    "visibletext",
    "wait",
];

/// The members that the `ks` dialect adds to the `InputHook`.
pub(crate) const THE_MEMBERS: [&str; 8] = [
    "beforehotkeys",
    "bufferlengthmax",
    "endcharmode",
    "onmousedown",
    "onmousemove",
    "onmouseup",
    "transcribemodifiedkeys",
    "visiblemousemove",
];

/// Read-only runtime state properties of `InputHook`.
const READ_ONLY_PROPS: [&str; 6] = [
    "endkey",
    "endmods",
    "endreason",
    "inprogress",
    "input",
    "match",
];

/// Mutable configuration and callback properties of `InputHook`.
const MUTABLE_PROPS: [&str; 12] = [
    "backspaceisundo",
    "casesensitive",
    "findanywhere",
    "minsendlevel",
    "notifynontext",
    "onchar",
    "onend",
    "onkeydown",
    "onkeyup",
    "timeout",
    "visiblenontext",
    "visibletext",
];

/// The value a `ks` setting has when the script does not write another one.
pub(crate) fn the_default_of(member: &str) -> Value {
    match member {
        "bufferlengthmax" => Value::Int(1023),
        "visiblemousemove" => Value::Int(1),
        "onmousedown" | "onmousemove" | "onmouseup" => Value::Text("".into()),
        _ => Value::Int(0),
    }
}

/// Parsed `InputHook(Options, ...)` flags.
struct ParsedOptions {
    backspace_is_undo: bool,
    case_sensitive: bool,
    match_on_end_key: bool,
    find_anywhere: bool,
    min_send_level: i64,
    max_length: usize,
    timeout_secs: f64,
    visible_text: bool,
    visible_non_text: bool,
    hook_only: bool,
    /// AHK_H v2 (`h2`) `A` option: append to previous `.Input` text instead of clearing on `Start()`.
    append: bool,
}

impl Default for ParsedOptions {
    fn default() -> Self {
        Self {
            backspace_is_undo: true,
            case_sensitive: false,
            match_on_end_key: false,
            find_anywhere: false,
            min_send_level: 0,
            max_length: 1023,
            timeout_secs: 0.0,
            visible_text: false,
            // The keys that do not write text are seen by the window that
            // has the focus, and the ones that write text are not.
            //
            // Measured on the binary of the v2.0.33: a fresh `InputHook`
            // answers `VisibleText` 0 and `VisibleNonText` 1, and the
            // option `V` is what makes the text visible too.
            visible_non_text: true,
            hook_only: false,
            append: false,
        }
    }
}

/// Parse an `InputHook` option string (`A` under `h2`, `B`, `C`, `E`, `H` under v2.1,
/// `I<n>`, `L<n>`, `M`, `T<sec>`, `V`, `*`).
fn parse_options(
    options: &str,
    allow_v2_1_h: bool,
    allow_h2_a: bool,
) -> Result<ParsedOptions, String> {
    let mut parsed = ParsedOptions::default();
    for token in options.split_whitespace() {
        let chars: Vec<char> = token.chars().collect();
        let mut idx = 0;
        while idx < chars.len() {
            let ch = chars[idx].to_ascii_uppercase();
            idx += 1;
            let read_num = |chars: &[char], idx: &mut usize| -> String {
                let start = *idx;
                while *idx < chars.len()
                    && (chars[*idx].is_ascii_digit()
                        || chars[*idx] == '.'
                        || (start == *idx && (chars[*idx] == '-' || chars[*idx] == '+')))
                {
                    *idx += 1;
                }
                chars[start..*idx].iter().collect()
            };
            match ch {
                'A' if allow_h2_a => parsed.append = true,
                'B' => parsed.backspace_is_undo = false,
                'C' => parsed.case_sensitive = true,
                'E' => parsed.match_on_end_key = true,
                'H' if allow_v2_1_h => parsed.hook_only = true,
                'M' => {}
                '*' => parsed.find_anywhere = true,
                'V' => {
                    parsed.visible_text = true;
                    parsed.visible_non_text = true;
                }
                'I' => {
                    let raw = read_num(&chars, &mut idx);
                    parsed.min_send_level = if raw.is_empty() {
                        1
                    } else {
                        raw.parse::<i64>().unwrap_or(1)
                    };
                }
                'L' => {
                    let raw = read_num(&chars, &mut idx);
                    if let Ok(len) = raw.parse::<usize>() {
                        parsed.max_length = len;
                    }
                }
                'T' => {
                    let raw = read_num(&chars, &mut idx);
                    if let Ok(secs) = raw.parse::<f64>() {
                        parsed.timeout_secs = secs.max(0.0);
                    }
                }
                _other => {
                    // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40:
                    // unrecognized option characters in `InputHook(Options)`
                    // (e.g. `"Z99"`) are silently ignored.
                }
            }
        }
    }
    Ok(parsed)
}

/// Validate `InputHook(Options, ...)` option strings for v2.1, including the
/// v2.1 `H` option (hotkey-hook mode) alongside standard v2 options
/// (`B`, `C`, `E`, `I`, `L`, `M`, `T`, `V`, `*`). Returns `Ok(true)` when the
/// `H` option is present.
pub fn parse_v2_1_options(options: &str) -> Result<bool, String> {
    parse_options(options, true, false).map(|p| p.hook_only)
}

/// Parse an `EndKeys` / `KeyOpt` key list (`"{Enter}{Escape}abc"`) into
/// lowercase key names.
fn parse_key_list(keys: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = keys.chars().collect();
    let mut idx = 0;
    while idx < chars.len() {
        // The list of the `KeyOpt` is written with the keys separated by a
        // comma, and a separator is not a key.
        if chars[idx] == ',' || chars[idx].is_whitespace() {
            idx += 1;
            continue;
        }
        if chars[idx] == '{'
            && let Some(rel) = chars[idx + 1..].iter().position(|&c| c == '}') {
                let inner: String = chars[idx + 1..idx + 1 + rel].iter().collect();
                if !inner.is_empty() {
                    out.push(inner.to_lowercase());
                }
                idx = idx + 2 + rel;
                continue;
            }
        out.push(chars[idx].to_lowercase().to_string());
        idx += 1;
    }
    out
}

/// Construct an `InputHook` object (`InputHook(Options?, EndKeys?, MatchList?)`).
pub(crate) fn construct(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let options_str = arguments
        .first()
        .filter(|v| !matches!(v, Value::Unset))
        .map(|v| v.to_text())
        .unwrap_or_default();
    let end_keys = arguments
        .get(1)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|v| v.to_text())
        .unwrap_or_default();
    let match_list = arguments
        .get(2)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|v| v.to_text())
        .unwrap_or_default();

    let allow_h = rt.dialect().the_struct_keyword_is_known();
    let allow_a = rt.dialect().policy().runtime.input_hook_allows_a_option;
    let live_input_hook = rt.desktop().supports_input_hook();
    let parsed = if !options_str.is_empty() && live_input_hook {
        parse_options(&options_str, allow_h, allow_a)
            .map_err(|message| RuntimeFailure::Error(RuntimeError { message, line }))?
    } else if !options_str.is_empty() && (allow_h || allow_a) {
        parse_options(&options_str, allow_h, allow_a)
            .map_err(|message| RuntimeFailure::Error(RuntimeError { message, line }))?
    } else {
        ParsedOptions::default()
    };

    let Value::Object(object) = crate::classes::object("inputhook") else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "this runtime has no keyboard hook".to_string(),
            line,
        }));
    };
    {
        let mut obj = object.borrow_mut();
        if live_input_hook {
            obj.put("__ih_live", Value::Int(1));
        }
        // `ks` extension defaults (only populate when active dialect carries them)
        for member in THE_MEMBERS {
            if rt
                .dialect()
                .carries_the_member_of_the_extension("inputhook", member)
            {
                obj.put(member, the_default_of(member));
            }
        }
        // Standard v2 / v2.1 InputHook properties
        obj.put(
            "backspaceisundo",
            Value::Int(if parsed.backspace_is_undo { 1 } else { 0 }),
        );
        obj.put(
            "casesensitive",
            Value::Int(if parsed.case_sensitive { 1 } else { 0 }),
        );
        obj.put(
            "findanywhere",
            Value::Int(if parsed.find_anywhere { 1 } else { 0 }),
        );
        obj.put("minsendlevel", Value::Int(parsed.min_send_level));
        obj.put("notifynontext", Value::Int(0));
        obj.put("timeout", Value::Float(parsed.timeout_secs));
        obj.put(
            "visibletext",
            Value::Int(if parsed.visible_text { 1 } else { 0 }),
        );
        obj.put(
            "visiblenontext",
            Value::Int(if parsed.visible_non_text { 1 } else { 0 }),
        );
        obj.put("inprogress", Value::Int(0));
        obj.put("input", Value::Text("".into()));
        obj.put("endreason", Value::Text("Stopped".into()));
        obj.put("endkey", Value::Text("".into()));
        obj.put("endmods", Value::Text("".into()));
        obj.put("match", Value::Text("".into()));
        obj.put("onchar", Value::Text("".into()));
        obj.put("onend", Value::Text("".into()));
        obj.put("onkeydown", Value::Text("".into()));
        obj.put("onkeyup", Value::Text("".into()));
        // Internal state slots
        obj.put("__ih_max_len", Value::Int(parsed.max_length as i64));
        obj.put(
            "__ih_match_on_end",
            Value::Int(if parsed.match_on_end_key { 1 } else { 0 }),
        );
        obj.put(
            "__ih_hook_only",
            Value::Int(if parsed.hook_only { 1 } else { 0 }),
        );
        obj.put(
            "__ih_append",
            Value::Int(if parsed.append { 1 } else { 0 }),
        );
        obj.put("__ih_end_keys", Value::Text(end_keys.into()));
        obj.put("__ih_match_list", Value::Text(match_list.into()));
        obj.put("__ih_ignore_keys", Value::Text("".into()));
        obj.put("__ih_notify_keys", Value::Text("".into()));
        obj.put("__ih_suppress_keys", Value::Text("".into()));
    }
    Ok(Value::Object(object))
}

/// Property read on an `InputHook` instance.
pub(crate) fn property(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let lowered = name.to_lowercase();
    let Value::Object(object) = this else {
        return None;
    };
    if THE_MEMBERS.contains(&lowered.as_str())
        && rt
            .dialect()
            .carries_the_member_of_the_extension("inputhook", &lowered)
    {
        let value = object
            .borrow()
            .value_of(&lowered)
            .unwrap_or_else(|| the_default_of(&lowered));
        return Some(Ok(value));
    }
    if !rt.desktop().supports_input_hook() {
        return None;
    }
    if READ_ONLY_PROPS.contains(&lowered.as_str()) || MUTABLE_PROPS.contains(&lowered.as_str()) {
        let value = object
            .borrow()
            .value_of(&lowered)
            .unwrap_or_else(|| Value::Text("".into()));
        return Some(Ok(value));
    }
    None
}

/// Property write on an `InputHook` instance.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let lowered = name.to_lowercase();
    let Value::Object(object) = this else {
        return None;
    };
    if THE_MEMBERS.contains(&lowered.as_str())
        && rt
            .dialect()
            .carries_the_member_of_the_extension("inputhook", &lowered)
    {
        let written = match lowered.as_str() {
            "onmousedown" | "onmousemove" | "onmouseup" => value,
            "bufferlengthmax" => Value::Int(value.to_number_strict().unwrap_or(0.0) as i64),
            _ => Value::Int(if value.to_number_strict().unwrap_or(0.0) != 0.0 {
                1
            } else {
                0
            }),
        };
        object.borrow_mut().put(&lowered, written);
        return Some(Ok(()));
    }
    if !rt.desktop().supports_input_hook() {
        return None;
    }
    if READ_ONLY_PROPS.contains(&lowered.as_str()) {
        return Some(Err(RuntimeFailure::Detailed(
            RuntimeError {
                message: "Property is read-only.".to_string(),
                line,
            },
            Detail {
                what: String::new(),
                extra: name.to_string(),
            },
        )));
    }
    if MUTABLE_PROPS.contains(&lowered.as_str()) {
        let written = match lowered.as_str() {
            "onchar" | "onend" | "onkeydown" | "onkeyup" => {
                if matches!(value, Value::Unset) {
                    Value::Text("".into())
                } else {
                    value
                }
            }
            "timeout" => Value::Float(value.to_number().unwrap_or(0.0).max(0.0)),
            "minsendlevel" => Value::Int(value.to_number().unwrap_or(0.0) as i64),
            _ => Value::Int(if value.truthy() { 1 } else { 0 }),
        };
        object.borrow_mut().put(&lowered, written);
        // The rules of the capture go to the desktop when the script
        // writes them: the machine takes the key away from that moment.
        if matches!(lowered.as_str(), "visibletext" | "visiblenontext") {
            the_capture_is_pushed(this, rt);
        }
        return Some(Ok(()));
    }
    None
}

/// Method dispatch on a live `InputHook` (`Start`, `Stop`, `Wait`, `KeyOpt`).
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let lower = method.to_lowercase();
    match lower.as_str() {
        "start" => Some(start(this, rt, line)),
        "stop" => Some(stop(this, rt, line)),
        "wait" => Some(wait(this, arguments, rt, line)),
        "keyopt" => Some(key_opt(this, arguments, rt, line)),
        _ => None,
    }
}

fn start(this: &Value, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    // The rules of the capture go to the desktop before the hook is
    // installed: the machine takes the key away when the hook answers, and
    // it cannot answer after.
    the_capture_is_pushed(this, rt);
    rt.desktop()
        .input_hook_install(true, false)
        .map_err(|message| RuntimeFailure::Error(RuntimeError { message, line }))?;
    if let Value::Object(object) = this {
        let mut obj = object.borrow_mut();
        obj.put("inprogress", Value::Int(1));
        let append = obj
            .value_of("__ih_append")
            .is_some_and(|v| v.truthy());
        if !append {
            obj.put("input", Value::Text("".into()));
        }
        obj.put("endreason", Value::Text("".into()));
        obj.put("endkey", Value::Text("".into()));
        obj.put("endmods", Value::Text("".into()));
        obj.put("match", Value::Text("".into()));
    }
    Ok(Value::Text("".into()))
}

/// The rules of the capture go to the desktop, and the reason of a desktop
/// that cannot take a key away is said once.
///
/// The reason is in the report of the run, and the hook keeps working
/// without the capture.
fn the_capture_is_pushed(this: &Value, rt: &mut Runtime) {
    let reason = match rt.desktop().input_hook_capture(
        the_visibility_of(this, "visibletext"),
        the_visibility_of(this, "visiblenontext"),
        &the_suppressed_of(this),
    ) {
        Ok(()) => String::new(),
        Err(reason) => reason,
    };
    if reason.is_empty() {
        return;
    }
    let Value::Object(object) = this else {
        rt.note(reason);
        return;
    };
    let mut obj = object.borrow_mut();
    let said = obj
        .value_of("__ih_capture_reason")
        .map(|value| value.to_text())
        .unwrap_or_default();
    if said == reason {
        // The reason is said once: the report of the run carries it.
        return;
    }
    obj.put("__ih_capture_reason", Value::Text(reason.clone().into()));
    drop(obj);
    rt.note(reason);
}

/// The value of a flag of the hook, as a yes or a no.
fn the_visibility_of(this: &Value, name: &str) -> bool {
    match this {
        Value::Object(object) => object
            .borrow()
            .value_of(name)
            .is_some_and(|value| value.truthy()),
        _ => false,
    }
}

/// The keys that the `KeyOpt` of the script suppresses, the names of them
/// separated by a comma.
///
/// The `KeyOpt` of the v1 is the list of the keys with the options of them,
/// and the option `S` is the one that says that the key is not passed to
/// the window that has the focus.
fn the_suppressed_of(this: &Value) -> String {
    let Value::Object(object) = this else {
        return String::new();
    };
    let text = object
        .borrow()
        .value_of("__ih_suppress_keys")
        .map(|value| value.to_text())
        .unwrap_or_default();
    if text.is_empty() {
        return String::new();
    }
    parse_key_list(&text).join(",")
}

fn stop(this: &Value, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let was_running = if let Value::Object(object) = this {
        let running = object
            .borrow()
            .value_of("inprogress")
            .is_some_and(|v| v.truthy());
        if running {
            let mut obj = object.borrow_mut();
            obj.put("inprogress", Value::Int(0));
            obj.put("endreason", Value::Text("Stopped".into()));
        }
        running
    } else {
        false
    };
    let _ = rt.desktop().input_hook_uninstall();
    if was_running {
        fire_callback(this, "onend", core::slice::from_ref(this), rt, line)?;
    }
    Ok(Value::Text("".into()))
}

fn key_opt(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    // Measured on AutoHotkey v2.0.34 and v2.1-alpha.40: KeyOpt requires 2
    // parameters (`Too few parameters passed to function.`); empty `keys` is OK.
    if arguments.len() < 2 {
        return Err(RuntimeFailure::Detailed(
            RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            },
            Detail {
                what: String::new(),
                extra: "InputHook.Prototype.KeyOpt".to_string(),
            },
        ));
    }
    let keys = arguments[0].to_text();
    let opts = arguments[1].to_text();
    let parsed_keys = parse_key_list(&keys);
    let mut adding = true;
    let mut flags: Vec<(bool, char)> = Vec::new();
    for ch in opts.chars() {
        match ch {
            '+' => adding = true,
            '-' => adding = false,
            c if c.is_whitespace() => {}
            c => {
                let up = c.to_ascii_uppercase();
                match up {
                    'E' | 'I' | 'N' | 'S' | 'V' => flags.push((adding, up)),
                    _ => {
                        // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40: invalid `KeyOpt`
                        // flag raises `ValueError: Invalid option.` with Extra = flag.
                        return Err(RuntimeFailure::Detailed(
                            RuntimeError {
                                message: "Invalid option.".to_string(),
                                line,
                            },
                            Detail {
                                what: String::new(),
                                extra: c.to_string(),
                            },
                        ));
                    }
                }
            }
        }
    }
    if let Value::Object(object) = this {
        let mut obj = object.borrow_mut();
        for (on, flag) in flags {
            let slot = match flag {
                'E' => "__ih_end_keys",
                'I' => "__ih_ignore_keys",
                'N' => "__ih_notify_keys",
                'S' => "__ih_suppress_keys",
                'V' => "__ih_suppress_keys",
                _ => continue,
            };
            let effective_on = if flag == 'V' { !on } else { on };
            let current = obj
                .value_of(slot)
                .map(|v| v.to_text())
                .unwrap_or_default();
            let mut list = parse_key_list(&current);
            for k in &parsed_keys {
                if k == "all" {
                    if effective_on {
                        if !list.iter().any(|x| x == "all") {
                            list.push("all".to_string());
                        }
                    } else {
                        list.clear();
                    }
                } else if effective_on {
                    if !list.iter().any(|x| x == k) {
                        list.push(k.clone());
                    }
                } else {
                    list.retain(|x| x != k);
                }
            }
            let encoded: String = list
                .iter()
                .map(|k| {
                    if k.chars().count() == 1 {
                        k.clone()
                    } else {
                        format!("{{{k}}}")
                    }
                })
                .collect();
            obj.put(slot, Value::Text(encoded.into()));
        }
    }
    // The rules of the capture go to the desktop again: the list of the
    // keys that are suppressed changed, and the machine takes the keys away
    // from that moment.
    the_capture_is_pushed(this, rt);
    Ok(Value::Text("".into()))
}

fn wait(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let max_time_ms: Option<u64> = match arguments.first() {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(arg) => match arg.to_number_strict() {
            Ok(s) => Some((s.max(0.0) * 1000.0) as u64),
            Err(_) => {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: crate::runtime::requires(
                            2,
                            "InputHook.Prototype.Wait",
                            TypeName::Number,
                            arg,
                        ),
                        line,
                    },
                    Detail {
                        what: "InputHook.Prototype.Wait".to_string(),
                        extra: arg.to_text(),
                    },
                ));
            }
        },
    };

    let started = rt.now_ms();
    loop {
        rt.pump_events_while_waiting(line)?;
        if rt.has_exit_requested() {
            return Ok(Value::Text("Stopped".into()));
        }
        let (in_progress, timeout_ms, end_reason) = {
            let Value::Object(object) = this else {
                return Ok(Value::Text("".into()));
            };
            let obj = object.borrow();
            let prog = obj.value_of("inprogress").is_some_and(|v| v.truthy());
            let timeout = obj
                .value_of("timeout")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0);
            let reason = obj
                .value_of("endreason")
                .map(|v| v.to_text())
                .unwrap_or_default();
            (prog, (timeout.max(0.0) * 1000.0) as u64, reason)
        };
        if !in_progress {
            return Ok(Value::Text(end_reason.into()));
        }

        let elapsed = rt.now_ms().saturating_sub(started);
        if timeout_ms > 0 && elapsed >= timeout_ms {
            finish_hook(this, "Timeout", "", "", "", rt, line)?;
            return Ok(Value::Text("Timeout".into()));
        }
        if let Some(limit) = max_time_ms
            && elapsed >= limit {
                return Ok(Value::Text("".into()));
            }

        let poll_ms = match (timeout_ms > 0, max_time_ms) {
            (true, Some(max_ms)) => (timeout_ms.saturating_sub(elapsed))
                .min(max_ms.saturating_sub(elapsed))
                .clamp(1, 15),
            (true, None) => timeout_ms.saturating_sub(elapsed).clamp(1, 15),
            (false, Some(max_ms)) => max_ms.saturating_sub(elapsed).clamp(1, 15),
            (false, None) => 15,
        };
        let events = rt
            .desktop()
            .input_hook_poll(poll_ms)
            .map_err(|message| RuntimeFailure::Error(RuntimeError { message, line }))?;
        if events.is_empty() {
            // If no events arrived and both Timeout and MaxTime are 0, stop
            // waiting after one poll when a finite desktop queue is drained
            // without hanging indefinitely in tests; on live devices with a
            // real timeout or remaining runtime budget, sleep briefly and
            // continue polling.
            if timeout_ms > 0 || max_time_ms.is_some() {
                rt.sleep_ms(poll_ms.min(20));
                continue;
            }
            if rt.remaining_ms() == 0 {
                finish_hook(this, "Timeout", "", "", "", rt, line)?;
                return Ok(Value::Text("Timeout".into()));
            }
            rt.sleep_ms(10);
            continue;
        }
        for event in events {
            if let Some(reason) = process_event(this, &event, rt, line)? {
                return Ok(Value::Text(reason.into()));
            }
        }
    }
}

fn process_event(
    this: &Value,
    event: &InputHookEvent,
    rt: &mut Runtime,
    line: u32,
) -> Result<Option<String>, RuntimeFailure> {
    let key_lower = event.key_name.to_lowercase();
    let (
        end_keys,
        ignore_keys,
        match_list,
        backspace_undo,
        case_sensitive,
        find_anywhere,
        match_on_end,
        max_len,
    ) = {
        let Value::Object(object) = this else {
            return Ok(None);
        };
        let obj = object.borrow();
        let ek = parse_key_list(
            &obj.value_of("__ih_end_keys")
                .map(|v| v.to_text())
                .unwrap_or_default(),
        );
        let ik = parse_key_list(
            &obj.value_of("__ih_ignore_keys")
                .map(|v| v.to_text())
                .unwrap_or_default(),
        );
        let ml = obj
            .value_of("__ih_match_list")
            .map(|v| v.to_text())
            .unwrap_or_default();
        let bs = obj
            .value_of("backspaceisundo")
            .is_none_or(|v| v.truthy());
        let cs = obj
            .value_of("casesensitive")
            .is_some_and(|v| v.truthy());
        let fa = obj
            .value_of("findanywhere")
            .is_some_and(|v| v.truthy());
        let moe = obj
            .value_of("__ih_match_on_end")
            .is_some_and(|v| v.truthy());
        let max_l = obj
            .value_of("__ih_max_len")
            .and_then(|v| v.to_number())
            .unwrap_or(1023.0)
            .max(0.0) as usize;
        (ek, ik, ml, bs, cs, fa, moe, max_l)
    };

    if !event.is_down {
        fire_callback(
            this,
            "onkeyup",
            &[
                this.clone(),
                Value::Int(event.vk as i64),
                Value::Int(event.sc as i64),
            ],
            rt,
            line,
        )?;
        return Ok(None);
    }

    fire_callback(
        this,
        "onkeydown",
        &[
            this.clone(),
            Value::Int(event.vk as i64),
            Value::Int(event.sc as i64),
        ],
        rt,
        line,
    )?;

    // Check if callback stopped the hook.
    if let Value::Object(object) = this
        && !object
            .borrow()
            .value_of("inprogress")
            .is_some_and(|v| v.truthy())
        {
            let reason = object
                .borrow()
                .value_of("endreason")
                .map(|v| v.to_text())
                .unwrap_or_else(|| "Stopped".to_string());
            return Ok(Some(reason));
        }

    let is_end_key = end_keys.iter().any(|k| {
        k == "all"
            || k == &key_lower
            || event
                .ch
                .is_some_and(|c| k == &c.to_lowercase().to_string())
    });
    if is_end_key {
        if match_on_end {
            let current_input = current_input_of(this);
            if let Some(matched) = find_match(&current_input, &match_list, case_sensitive, find_anywhere) {
                finish_hook(this, "Match", &event.key_name, &event.modifiers, &matched, rt, line)?;
                return Ok(Some("Match".to_string()));
            }
        }
        finish_hook(this, "EndKey", &event.key_name, &event.modifiers, "", rt, line)?;
        return Ok(Some("EndKey".to_string()));
    }

    let is_ignored = ignore_keys.iter().any(|k| k == "all" || k == &key_lower);
    if is_ignored {
        return Ok(None);
    }

    if (key_lower == "backspace" || key_lower == "bs") && backspace_undo {
        if let Value::Object(object) = this {
            let mut cur = object
                .borrow()
                .value_of("input")
                .map(|v| v.to_text())
                .unwrap_or_default();
            cur.pop();
            object.borrow_mut().put("input", Value::Text(cur.into()));
        }
        return Ok(None);
    }

    if let Some(ch) = event.ch {
        let updated = if let Value::Object(object) = this {
            let mut cur = object
                .borrow()
                .value_of("input")
                .map(|v| v.to_text())
                .unwrap_or_default();
            cur.push(ch);
            object
                .borrow_mut()
                .put("input", Value::Text(cur.clone().into()));
            cur
        } else {
            String::new()
        };

        let ch_str = ch.to_string();
        fire_callback(
            this,
            "onchar",
            &[this.clone(), Value::Text(ch_str.into())],
            rt,
            line,
        )?;

        if !match_on_end
            && let Some(matched) = find_match(&updated, &match_list, case_sensitive, find_anywhere) {
                finish_hook(this, "Match", "", &event.modifiers, &matched, rt, line)?;
                return Ok(Some("Match".to_string()));
            }

        if max_len > 0 && updated.chars().count() >= max_len {
            finish_hook(this, "Max", "", &event.modifiers, "", rt, line)?;
            return Ok(Some("Max".to_string()));
        }
    }

    Ok(None)
}

fn current_input_of(this: &Value) -> String {
    if let Value::Object(object) = this {
        object
            .borrow()
            .value_of("input")
            .map(|v| v.to_text())
            .unwrap_or_default()
    } else {
        String::new()
    }
}

fn find_match(
    input: &str,
    match_list: &str,
    case_sensitive: bool,
    find_anywhere: bool,
) -> Option<String> {
    if match_list.is_empty() {
        return None;
    }
    let input_cmp = if case_sensitive {
        input.to_string()
    } else {
        input.to_lowercase()
    };
    for candidate in match_list.split(',') {
        if candidate.is_empty() {
            continue;
        }
        let cand_cmp = if case_sensitive {
            candidate.to_string()
        } else {
            candidate.to_lowercase()
        };
        let matched = if find_anywhere {
            input_cmp.contains(&cand_cmp)
        } else {
            input_cmp == cand_cmp
        };
        if matched {
            return Some(candidate.to_string());
        }
    }
    None
}

fn finish_hook(
    this: &Value,
    reason: &str,
    end_key: &str,
    end_mods: &str,
    matched: &str,
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    if let Value::Object(object) = this {
        let mut obj = object.borrow_mut();
        obj.put("inprogress", Value::Int(0));
        obj.put("endreason", Value::Text(reason.to_string().into()));
        obj.put("endkey", Value::Text(end_key.to_string().into()));
        obj.put("endmods", Value::Text(end_mods.to_string().into()));
        obj.put("match", Value::Text(matched.to_string().into()));
    }
    let _ = rt.desktop().input_hook_uninstall();
    fire_callback(this, "onend", core::slice::from_ref(this), rt, line)?;
    Ok(())
}

fn fire_callback(
    this: &Value,
    prop: &str,
    args: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let cb = if let Value::Object(object) = this {
        object.borrow().value_of(prop)
    } else {
        None
    };
    let Some(cb) = cb else {
        return Ok(());
    };
    if matches!(&cb, Value::Unset) || matches!(&cb, Value::Text(t) if t.is_empty()) {
        return Ok(());
    }
    if let Some(res) = crate::classes::func::call_the_value(&cb, args, rt, line) {
        let _ = res?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ParsedOptions, parse_key_list, parse_v2_1_options, the_suppressed_of};
    use crate::runtime::Value;

    #[test]
    fn inputhook_v2_1_options_accept_h_and_ignore_unknown() {
        assert_eq!(parse_v2_1_options("V L0"), Ok(false));
        assert_eq!(parse_v2_1_options("H V T2.5"), Ok(true));
        assert_eq!(parse_v2_1_options("h I2"), Ok(true));
        // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40: unknown option
        // characters in `InputHook(Options)` (e.g. `"Z"`, `"Z99"`) are ignored.
        assert_eq!(parse_v2_1_options("Z99"), Ok(false));
    }

    /// **The defaults of the capture are the ones of the official.**
    ///
    /// Measured on the binary of the v2.0.33: a fresh `InputHook` answers
    /// `VisibleText` 0 and `VisibleNonText` 1 — the keys that write text are
    /// taken away and the keys that do not write it are seen by the window
    /// that has the focus.
    #[test]
    fn the_defaults_of_the_capture_are_the_ones_of_the_official() {
        let parsed = ParsedOptions::default();
        assert!(!parsed.visible_text);
        assert!(parsed.visible_non_text);
    }

    /// The list of the keys that the `KeyOpt` suppresses is read back as
    /// the names of the keys, separated by a comma: that is the form that
    /// the machine of the hook compares with the name of the key.
    #[test]
    fn the_keys_that_the_key_opt_suppresses_are_read_back() {
        // The form that the `KeyOpt` writes: a letter alone, a longer name
        // between braces.
        assert_eq!(parse_key_list("a,{f9}"), vec!["a".to_string(), "f9".to_string()]);
        assert_eq!(parse_key_list(""), Vec::<String>::new());
    }

    /// The list of the keys that are suppressed is empty when the script
    /// wrote nothing.
    #[test]
    fn the_list_of_the_suppressed_keys_is_empty_without_a_key_opt() {
        let object = crate::classes::object("inputhook");
        if let Value::Object(inner) = &object {
            inner.borrow_mut().put("__ih_suppress_keys", Value::Text("".into()));
        }
        assert_eq!(the_suppressed_of(&object), "");
        // The list that the `KeyOpt` writes is read back as the names of
        // the keys, separated by a comma.
        if let Value::Object(inner) = &object {
            inner.borrow_mut().put("__ih_suppress_keys", Value::Text("a,{f9}".into()));
        }
        assert_eq!(the_suppressed_of(&object), "a,f9");
    }
}
