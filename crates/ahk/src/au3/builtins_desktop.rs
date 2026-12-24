//! AU6 Desktop automation, Windows, Controls, Input, Screen, Process/Stdio,
//! Dialogs, and System built-ins (94 functions).
//!
//! Routes all host interactions strictly through `Desktop` and `crate::keys` /
//! `crate::dialogs` (`#![no_std]` / `alloc`-only, zero AHK dialect coupling).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::au3::runtime::{Au3Engine, Au3ProcStream};
use crate::au3::types::{Au3Array, Au3Value};
use crate::desktop::{
    ControlAnswer, ControlEdit, InputOptions, TitleMatch, WaitFor, WindowAnswer, WindowInfo,
};
use crate::runtime::{RuntimeError, RuntimeFailure, TheBox};

pub const DESKTOP_BUILTINS: &[&str] = &[
    "Beep",
    "BlockInput",
    "Break",
    "ClipGet",
    "ClipPut",
    "ControlClick",
    "ControlCommand",
    "ControlDisable",
    "ControlEnable",
    "ControlFocus",
    "ControlGetFocus",
    "ControlGetHandle",
    "ControlGetPos",
    "ControlGetText",
    "ControlHide",
    "ControlListView",
    "ControlMove",
    "ControlSend",
    "ControlSetText",
    "ControlShow",
    "ControlTreeView",
    "HotKeySet",
    "InputBox",
    "MemGetStats",
    "MouseClick",
    "MouseClickDrag",
    "MouseDown",
    "MouseGetCursor",
    "MouseGetPos",
    "MouseMove",
    "MouseUp",
    "MouseWheel",
    "MsgBox",
    "PixelChecksum",
    "PixelGetColor",
    "PixelSearch",
    "ProcessClose",
    "ProcessExists",
    "ProcessGetStats",
    "ProcessList",
    "ProcessSetPriority",
    "ProcessWait",
    "ProcessWaitClose",
    "ProgressOff",
    "ProgressOn",
    "ProgressSet",
    "Run",
    "RunAs",
    "RunAsWait",
    "RunWait",
    "Send",
    "SendKeepActive",
    "ShellExecute",
    "ShellExecuteWait",
    "Shutdown",
    "SoundPlay",
    "SoundSetWaveVolume",
    "SplashImageOn",
    "SplashOff",
    "SplashTextOn",
    "StatusbarGetText",
    "StderrRead",
    "StdinWrite",
    "StdioClose",
    "StdoutRead",
    "ToolTip",
    "WinActivate",
    "WinActive",
    "WinClose",
    "WinExists",
    "WinFlash",
    "WinGetCaretPos",
    "WinGetClassList",
    "WinGetClientSize",
    "WinGetHandle",
    "WinGetPos",
    "WinGetProcess",
    "WinGetState",
    "WinGetText",
    "WinGetTitle",
    "WinKill",
    "WinList",
    "WinMenuSelectItem",
    "WinMinimizeAll",
    "WinMinimizeAllUndo",
    "WinMove",
    "WinSetOnTop",
    "WinSetState",
    "WinSetTitle",
    "WinSetTrans",
    "WinWait",
    "WinWaitActive",
    "WinWaitClose",
    "WinWaitNotActive",
];

pub fn canonical_name(lower: &str) -> Option<&'static str> {
    DESKTOP_BUILTINS
        .iter()
        .copied()
        .find(|n| n.eq_ignore_ascii_case(lower))
}

fn err(msg: impl Into<String>, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: msg.into(),
        line,
    })
}

fn need_args(name: &str, args: &[Au3Value], min: usize, max: usize, line: u32) -> Result<(), RuntimeFailure> {
    if args.len() < min || args.len() > max {
        Err(err(
            format!("{name}() called with wrong number of args (got {}, expected {min}..={max}).", args.len()),
            line,
        ))
    } else {
        Ok(())
    }
}

/// Translate AutoIt's `WinTitleMatchMode` + advanced `[TITLE:...; CLASS:...; HANDLE:...]` syntax
/// into `(title_query, TitleMatch)`.
fn resolve_win_query(val: &Au3Value, eng: &Au3Engine<'_, '_>) -> (String, TitleMatch) {
    if let Au3Value::HWnd(h) | Au3Value::Ptr(h) = val {
        return (format!("ahk_id {h}"), TitleMatch::Exact);
    }
    let raw = val.to_au3_string();
    let mode_num = eng.options.win_title_match_mode.abs();
    let default_mode = match mode_num {
        2 => TitleMatch::Contains,
        3 => TitleMatch::Exact,
        _ => TitleMatch::Starts,
    };

    if let Some(inner) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let mut title = String::new();
        let mut class = String::new();
        let mut handle = String::new();
        let mut mode = default_mode;
        for part in inner.split(';') {
            let p = part.trim();
            if p.eq_ignore_ascii_case("ACTIVE") {
                return ("A".to_string(), TitleMatch::Exact);
            }
            if p.eq_ignore_ascii_case("LAST") {
                if let Some(last) = eng.last_win_hwnd {
                    return (format!("ahk_id {last}"), TitleMatch::Exact);
                }
                return ("A".to_string(), TitleMatch::Exact);
            }
            if let Some((k, v)) = p.split_once(':') {
                let ku = k.trim().to_ascii_uppercase();
                let val = v.trim();
                match ku.as_str() {
                    "TITLE" => title = val.to_string(),
                    "REGEXPTITLE" => {
                        title = val.to_string();
                        mode = TitleMatch::Pattern;
                    }
                    "CLASS" => class = format!("ahk_class {val}"),
                    "HANDLE" => handle = format!("ahk_id {val}"),
                    _ => {}
                }
            }
        }
        if !handle.is_empty() {
            return (handle, TitleMatch::Exact);
        }
        let combined = match (title.is_empty(), class.is_empty()) {
            (false, false) => format!("{title} {class}"),
            (false, true) => title,
            (true, false) => class,
            (true, true) => String::new(),
        };
        return (combined, mode);
    }
    (raw, default_mode)
}

fn find_first_window(val: &Au3Value, eng: &mut Au3Engine<'_, '_>) -> Option<WindowInfo> {
    let (query, mode) = resolve_win_query(val, eng);
    if query == "A" {
        if let Ok(Some(w)) = eng.rt.au3_desktop().active_window(false) {
            if w.id != 0 {
                eng.last_win_hwnd = Some(w.id as usize);
            }
            return Some(w);
        }
        return None;
    }
    if let Ok(list) = eng.rt.au3_desktop().matching_windows(&query, mode)
        && let Some(first) = list.into_iter().next()
    {
        let h = parse_hwnd_str(&first.id);
        if h != 0 {
            eng.last_win_hwnd = Some(h);
        }
        if let Ok(all) = eng.rt.au3_desktop().windows()
            && let Some(found) = all.into_iter().find(|w| w.id as usize == h)
        {
            return Some(found);
        }
        return Some(WindowInfo {
            id: h as i64,
            title: String::new(),
            class: first.class,
            active: false,
            exe: String::new(),
            pid: 0,
            text: String::new(),
        });
    }
    None
}

fn parse_hwnd_str(id: &str) -> usize {
    let t = id.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).unwrap_or(0)
    } else {
        t.parse::<usize>().unwrap_or(0)
    }
}

/// AutoIt `Send()` syntax parser supporting `{KEY}`, `{KEY N}`, `{KEY down}`, `{KEY up}`,
/// `{ASC N}`, and `^`/`+`/`!`/`#` modifiers.
fn send_au3_keys(text: &str, eng: &mut Au3Engine<'_, '_>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut mods: Vec<String> = Vec::new();
    while i < bytes.len() {
        let ch = bytes[i] as char;
        match ch {
            '^' => {
                mods.push("ctrl".to_string());
                i += 1;
            }
            '+' => {
                mods.push("shift".to_string());
                i += 1;
            }
            '!' => {
                mods.push("alt".to_string());
                i += 1;
            }
            '#' => {
                mods.push("win".to_string());
                i += 1;
            }
            '{' => {
                if let Some(rel_end) = text[i + 1..].find('}') {
                    let inner = &text[i + 1..i + 1 + rel_end];
                    i += rel_end + 2;
                    let mut parts = inner.split_whitespace();
                    let raw_key = parts.next().unwrap_or("");
                    let arg = parts.next();
                    if raw_key.eq_ignore_ascii_case("ASC") {
                        if let Some(code_str) = arg
                            && let Ok(code) = code_str.parse::<u32>()
                            && let Some(c) = char::from_u32(code)
                        {
                            let s = alloc::string::ToString::to_string(&c);
                            let _ = eng.rt.au3_desktop().type_text(&s);
                        }
                        mods.clear();
                        continue;
                    }
                    let key_name = normalize_au3_send_key(raw_key);
                    match arg.map(|s| s.to_ascii_lowercase()).as_deref() {
                        Some("down") => {
                            let _ = eng.rt.au3_desktop().key_down(&key_name);
                        }
                        Some("up") => {
                            let _ = eng.rt.au3_desktop().key_up(&key_name);
                        }
                        Some("on") => {
                            let _ = eng.rt.au3_desktop().set_lock(&key_name, true);
                        }
                        Some("off") => {
                            let _ = eng.rt.au3_desktop().set_lock(&key_name, false);
                        }
                        Some("toggle") => {
                            let cur = eng.rt.au3_desktop().lock_is_on(&key_name).unwrap_or(false);
                            let _ = eng.rt.au3_desktop().set_lock(&key_name, !cur);
                        }
                        Some(n_str) => {
                            let count = n_str.parse::<usize>().unwrap_or(1).min(10_000);
                            for _ in 0..count {
                                let _ = eng.rt.au3_desktop().press_key(&key_name, &mods);
                            }
                        }
                        None => {
                            let _ = eng.rt.au3_desktop().press_key(&key_name, &mods);
                        }
                    }
                    mods.clear();
                } else {
                    let _ = eng.rt.au3_desktop().type_text(&text[i..]);
                    break;
                }
            }
            _ => {
                let c = text[i..].chars().next().unwrap();
                i += c.len_utf8();
                if mods.is_empty() {
                    let mut buf = [0u8; 4];
                    let _ = eng.rt.au3_desktop().type_keys(c.encode_utf8(&mut buf));
                } else {
                    let mut buf = [0u8; 4];
                    let _ = eng
                        .rt
                        .au3_desktop()
                        .press_key(c.encode_utf8(&mut buf), &mods);
                    mods.clear();
                }
            }
        }
    }
}

fn normalize_au3_send_key(k: &str) -> String {
    match k.to_ascii_uppercase().as_str() {
        "BS" | "BACKSPACE" => "BackSpace".to_string(),
        "DEL" | "DELETE" => "Delete".to_string(),
        "INS" | "INSERT" => "Insert".to_string(),
        "ESC" | "ESCAPE" => "Escape".to_string(),
        "ENTER" => "Enter".to_string(),
        "SPACE" => "Space".to_string(),
        "TAB" => "Tab".to_string(),
        "PGUP" => "PageUp".to_string(),
        "PGDN" => "PageDown".to_string(),
        "PRINTSCREEN" => "PrintScreen".to_string(),
        "LWIN" => "LWin".to_string(),
        "RWIN" => "RWin".to_string(),
        "LCTRL" | "CTRLDOWN" => "LCtrl".to_string(),
        "RCTRL" => "RCtrl".to_string(),
        "LSHIFT" | "SHIFTDOWN" => "LShift".to_string(),
        "RSHIFT" => "RShift".to_string(),
        "LALT" | "ALTDOWN" => "LAlt".to_string(),
        "RALT" => "RAlt".to_string(),
        "APPSKEY" => "AppsKey".to_string(),
        "CAPSLOCK" => "CapsLock".to_string(),
        "NUMLOCK" => "NumLock".to_string(),
        "SCROLLLOCK" => "ScrollLock".to_string(),
        "NUMPADMULT" => "NumpadMult".to_string(),
        "NUMPADDIV" => "NumpadDiv".to_string(),
        "NUMPADADD" => "NumpadAdd".to_string(),
        "NUMPADSUB" => "NumpadSub".to_string(),
        "NUMPADDOT" => "NumpadDot".to_string(),
        "NUMPADENTER" => "NumpadEnter".to_string(),
        _ => k.to_string(),
    }
}

fn normalize_mouse_button(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "left" | "main" | "primary" => "left",
        "right" | "menu" | "secondary" => "right",
        "middle" => "middle",
        _ => "left",
    }
}

fn msgbox_button_id(name: &str) -> i32 {
    match name.to_ascii_lowercase().as_str() {
        "ok" => 1,
        "cancel" => 2,
        "abort" => 3,
        "retry" => 4,
        "ignore" => 5,
        "yes" => 6,
        "no" => 7,
        "tryagain" => 10,
        "continue" => 11,
        "timeout" => -1,
        _ => 1,
    }
}

pub(crate) fn dispatch(
    lower: &str,
    args: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    eng.set_error(0, 0);

    match lower {
        // ---- Dialogs & UI Notifications ----
        "msgbox" => {
            need_args("MsgBox", args, 3, 5, line)?;
            let flags = args[0].to_i64();
            let title = args[1].to_au3_string();
            let text = args[2].to_au3_string();
            let timeout = args.get(3).map(|v| v.to_f64()).filter(|&t| t > 0.0);
            if crate::dialogs::the_dialogs_answer_themselves()
                || crate::dialogs::the_gui_is_headless()
            {
                let answer = "OK".to_string();
                eng.rt.au3_record_dialog(TheBox {
                    line,
                    options: flags,
                    buttons: vec!["OK".to_string()],
                    icon: (flags >> 4) & 0xF,
                    default: 1,
                    timeout,
                    answer: answer.clone(),
                    title,
                    text,
                });
                return Ok(Au3Value::Int32(msgbox_button_id(&answer)));
            }
            match eng.rt.au3_desktop().msg_box(&text, &title, flags) {
                Ok(btn) => Ok(Au3Value::Int32(msgbox_button_id(&btn))),
                Err(_) => Ok(Au3Value::Int32(1)),
            }
        }
        "inputbox" => {
            need_args("InputBox", args, 2, 10, line)?;
            let title = args[0].to_au3_string();
            let prompt = args[1].to_au3_string();
            let default = args.get(2).map(|v| v.to_au3_string()).unwrap_or_default();
            if crate::dialogs::the_dialogs_answer_themselves()
                || crate::dialogs::the_gui_is_headless()
            {
                return Ok(Au3Value::String(default));
            }
            let opts = InputOptions::default();
            match eng.rt.au3_desktop().input_box(&prompt, &title, &opts, &default) {
                Ok(ans) => {
                    if ans.result.eq_ignore_ascii_case("Cancel") {
                        eng.set_error(1, 0);
                        Ok(Au3Value::String(String::new()))
                    } else {
                        Ok(Au3Value::String(ans.value))
                    }
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "tooltip" => {
            need_args("ToolTip", args, 1, 6, line)?;
            let text = args[0].to_au3_string();
            let x = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let y = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let _ = eng.rt.au3_desktop().tooltip_show(&text, x, y);
            Ok(Au3Value::Int32(1))
        }
        "progresson" | "progressset" | "progressoff" | "splashtexton" | "splashimageon"
        | "splashoff" => Ok(Au3Value::Int32(1)),

        // ---- Clipboard ----
        "clipget" => {
            need_args("ClipGet", args, 0, 0, line)?;
            match eng.rt.au3_desktop().clipboard_read() {
                Ok(s) => Ok(Au3Value::String(s)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "clipput" => {
            need_args("ClipPut", args, 1, 1, line)?;
            let text = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().clipboard_write(&text).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }

        // ---- Keyboard & HotKeys ----
        "send" => {
            need_args("Send", args, 1, 2, line)?;
            let text = args[0].to_au3_string();
            let raw = args.get(1).map(|v| v.to_i64()).unwrap_or(0) == 1;
            if raw {
                let _ = eng.rt.au3_desktop().type_text(&text);
            } else {
                send_au3_keys(&text, eng);
            }
            Ok(Au3Value::Int32(1))
        }
        "sendkeepactive" => {
            need_args("SendKeepActive", args, 1, 2, line)?;
            Ok(Au3Value::Int32(1))
        }
        "hotkeyset" => {
            need_args("HotKeySet", args, 1, 2, line)?;
            let key = args[0].to_au3_string();
            if let Some(func) = args.get(1) {
                let fname = func.to_au3_string();
                if fname.is_empty() {
                    eng.hotkeys.remove(&key.to_ascii_lowercase());
                } else {
                    eng.hotkeys.insert(key.to_ascii_lowercase(), fname);
                }
            } else {
                eng.hotkeys.remove(&key.to_ascii_lowercase());
            }
            Ok(Au3Value::Int32(1))
        }
        "blockinput" => {
            need_args("BlockInput", args, 1, 1, line)?;
            Ok(Au3Value::Int32(1))
        }

        // ---- Mouse ----
        "mousegetpos" => {
            need_args("MouseGetPos", args, 0, 1, line)?;
            let (x, y) = eng.rt.au3_desktop().mouse_position().unwrap_or((0, 0));
            if let Some(dim) = args.first() {
                match dim.to_i64() {
                    0 => Ok(Au3Value::Int32(x as i32)),
                    1 => Ok(Au3Value::Int32(y as i32)),
                    _ => {
                        eng.set_error(1, 0);
                        Ok(Au3Value::Int32(0))
                    }
                }
            } else {
                Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                    Au3Value::Int32(x as i32),
                    Au3Value::Int32(y as i32),
                ]))))
            }
        }
        "mousemove" => {
            need_args("MouseMove", args, 2, 3, line)?;
            let x = args[0].to_i64();
            let y = args[1].to_i64();
            let ok = eng.rt.au3_desktop().move_pointer(x, y).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "mouseclick" => {
            need_args("MouseClick", args, 1, 5, line)?;
            let btn = normalize_mouse_button(&args[0].to_au3_string());
            let (cur_x, cur_y) = eng.rt.au3_desktop().mouse_position().unwrap_or((0, 0));
            let x = args
                .get(1)
                .filter(|v| !matches!(v, Au3Value::Default))
                .map(|v| v.to_i64())
                .unwrap_or(cur_x);
            let y = args
                .get(2)
                .filter(|v| !matches!(v, Au3Value::Default))
                .map(|v| v.to_i64())
                .unwrap_or(cur_y);
            let clicks = args.get(3).map(|v| v.to_i64().max(1) as u32).unwrap_or(1);
            let ok = eng.rt.au3_desktop().click(x, y, btn, clicks).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "mouseclickdrag" => {
            need_args("MouseClickDrag", args, 5, 6, line)?;
            let btn = normalize_mouse_button(&args[0].to_au3_string());
            let x1 = args[1].to_i64();
            let y1 = args[2].to_i64();
            let x2 = args[3].to_i64();
            let y2 = args[4].to_i64();
            let _ = eng.rt.au3_desktop().mouse_down(Some(x1), Some(y1), btn);
            let _ = eng.rt.au3_desktop().move_pointer(x2, y2);
            let ok = eng.rt.au3_desktop().mouse_up(Some(x2), Some(y2), btn).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "mousedown" => {
            need_args("MouseDown", args, 1, 1, line)?;
            let btn = normalize_mouse_button(&args[0].to_au3_string());
            let _ = eng.rt.au3_desktop().mouse_down(None, None, btn);
            Ok(Au3Value::Int32(1))
        }
        "mouseup" => {
            need_args("MouseUp", args, 1, 1, line)?;
            let btn = normalize_mouse_button(&args[0].to_au3_string());
            let _ = eng.rt.au3_desktop().mouse_up(None, None, btn);
            Ok(Au3Value::Int32(1))
        }
        "mousewheel" => {
            need_args("MouseWheel", args, 1, 2, line)?;
            let dir = args[0].to_au3_string();
            let clicks = args.get(1).map(|v| v.to_i64().max(1) as u32).unwrap_or(1);
            let _ = eng.rt.au3_desktop().mouse_wheel(None, None, &dir, clicks);
            Ok(Au3Value::Int32(1))
        }
        "mousegetcursor" => {
            need_args("MouseGetCursor", args, 0, 0, line)?;
            let shape = eng.rt.au3_desktop().cursor_shape().unwrap_or_default();
            let id = match shape.to_ascii_lowercase().as_str() {
                "arrow" => 2,
                "ibeam" => 5,
                "wait" => 15,
                "cross" => 3,
                "hand" => 0,
                _ => 2,
            };
            Ok(Au3Value::Int32(id))
        }

        // ---- Screen / Pixels ----
        "pixelgetcolor" => {
            need_args("PixelGetColor", args, 2, 3, line)?;
            let x = args[0].to_i64();
            let y = args[1].to_i64();
            match eng.rt.au3_desktop().pixel(x, y) {
                Ok(hex) => {
                    let clean = hex.trim().trim_start_matches('#').trim_start_matches("0x");
                    let v = i32::from_str_radix(clean, 16).unwrap_or(0);
                    Ok(Au3Value::Int32(v))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(-1))
                }
            }
        }
        "pixelsearch" => {
            need_args("PixelSearch", args, 5, 8, line)?;
            let x1 = args[0].to_i64();
            let y1 = args[1].to_i64();
            let x2 = args[2].to_i64();
            let y2 = args[3].to_i64();
            let color = format!("#{:06X}", args[4].to_i64() & 0xFF_FFFF);
            match eng.rt.au3_desktop().pixel_search(x1, y1, x2, y2, &color) {
                Ok(Some((px, py))) => Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                    Au3Value::Int32(px as i32),
                    Au3Value::Int32(py as i32),
                ])))),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "pixelchecksum" => {
            need_args("PixelChecksum", args, 4, 7, line)?;
            let x1 = args[0].to_i64();
            let y1 = args[1].to_i64();
            let x2 = args[2].to_i64();
            let y2 = args[3].to_i64();
            let step = args.get(4).map(|v| v.to_i64().max(1)).unwrap_or(1);
            // Adler-32 over RGB bytes (AutoIt default mode 0)
            let mut s1: u32 = 1;
            let mut s2: u32 = 0;
            let mut y = y1;
            while y <= y2 {
                let mut x = x1;
                while x <= x2 {
                    let rgb = eng
                        .rt
                        .au3_desktop()
                        .pixel(x, y)
                        .ok()
                        .and_then(|h| u32::from_str_radix(h.trim_start_matches('#'), 16).ok())
                        .unwrap_or(0);
                    for byte in [((rgb >> 16) & 0xFF), ((rgb >> 8) & 0xFF), (rgb & 0xFF)] {
                        s1 = (s1 + byte) % 65521;
                        s2 = (s2 + s1) % 65521;
                    }
                    x += step;
                }
                y += step;
            }
            let sum = ((s2 << 16) | s1) as i64;
            Ok(Au3Value::from_i64(sum))
        }

        // ---- Windows (28 functions) ----
        "winexists" => {
            need_args("WinExists", args, 1, 2, line)?;
            let (q, mode) = resolve_win_query(&args[0], eng);
            let exists = matches!(
                eng.rt.au3_desktop().window_exists(&q, mode),
                Ok(WindowAnswer::Active | WindowAnswer::NotActive)
            );
            Ok(Au3Value::Int32(if exists { 1 } else { 0 }))
        }
        "winactive" => {
            need_args("WinActive", args, 1, 2, line)?;
            let (q, mode) = resolve_win_query(&args[0], eng);
            if matches!(
                eng.rt.au3_desktop().window_active(&q, mode),
                Ok(WindowAnswer::Active)
            ) {
                let h = find_first_window(&args[0], eng)
                    .map(|w| w.id as usize)
                    .unwrap_or(1);
                Ok(Au3Value::HWnd(h))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winactivate" => {
            need_args("WinActivate", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let _ = eng.rt.au3_desktop().activate_window(&w);
                Ok(Au3Value::HWnd(w.id as usize))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winclose" | "winkill" => {
            need_args(lower, args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let st = if lower == "winkill" { "kill" } else { "close" };
                let ok = eng.rt.au3_desktop().set_window_state(&w, st).is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "wingethandle" => {
            need_args("WinGetHandle", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                Ok(Au3Value::HWnd(w.id as usize))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::HWnd(0))
            }
        }
        "wingettitle" => {
            need_args("WinGetTitle", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                Ok(Au3Value::String(w.title))
            } else {
                Ok(Au3Value::String(String::new()))
            }
        }
        "winsettitle" => {
            need_args("WinSetTitle", args, 3, 3, line)?;
            let new_title = args[2].to_au3_string();
            if let Some(w) = find_first_window(&args[0], eng) {
                let ok = eng.rt.au3_desktop().set_window_title(&w, &new_title).is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "wingettext" => {
            need_args("WinGetText", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let id_str = format!("{}", w.id);
                match eng.rt.au3_desktop().window_text(&id_str) {
                    Ok(Some(t)) => Ok(Au3Value::String(t)),
                    _ => Ok(Au3Value::String(String::new())),
                }
            } else {
                Ok(Au3Value::String(String::new()))
            }
        }
        "wingetclasslist" => {
            need_args("WinGetClassList", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let id_str = format!("{}", w.id);
                match eng.rt.au3_desktop().window_controls(&id_str, false) {
                    Ok(Some(s)) => Ok(Au3Value::String(s)),
                    _ => Ok(Au3Value::String(String::new())),
                }
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::String(String::new()))
            }
        }
        "wingetpos" | "wingetclientsize" => {
            need_args(lower, args, 1, 2, line)?;
            let (q, mode) = resolve_win_query(&args[0], eng);
            match eng.rt.au3_desktop().window_geometry(&q, mode) {
                Ok(Some(g)) => {
                    if lower == "wingetclientsize" {
                        Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                            Au3Value::Int32(g.width as i32),
                            Au3Value::Int32(g.height as i32),
                        ]))))
                    } else {
                        Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                            Au3Value::Int32(g.x as i32),
                            Au3Value::Int32(g.y as i32),
                            Au3Value::Int32(g.width as i32),
                            Au3Value::Int32(g.height as i32),
                        ]))))
                    }
                }
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "wingetprocess" => {
            need_args("WinGetProcess", args, 1, 2, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            match eng.rt.au3_desktop().window_pid(&q) {
                Ok(Some(pid)) => Ok(Au3Value::Int32(pid as i32)),
                _ => Ok(Au3Value::Int32(-1)),
            }
        }
        "wingetstate" => {
            need_args("WinGetState", args, 1, 2, line)?;
            let (q, mode) = resolve_win_query(&args[0], eng);
            match eng.rt.au3_desktop().window_exists(&q, mode) {
                Ok(WindowAnswer::Active) => Ok(Au3Value::Int32(1 | 2 | 4 | 8)),
                Ok(WindowAnswer::NotActive) => Ok(Au3Value::Int32(1 | 2 | 4)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "wingetcaretpos" => {
            need_args("WinGetCaretPos", args, 0, 0, line)?;
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                Au3Value::Int32(0),
                Au3Value::Int32(0),
            ]))))
        }
        "winlist" => {
            need_args("WinList", args, 0, 2, line)?;
            let (q, mode) = args
                .first()
                .map(|v| resolve_win_query(v, eng))
                .unwrap_or_else(|| (String::new(), TitleMatch::Contains));
            let all_wins = eng.rt.au3_desktop().windows().unwrap_or_default();
            match eng.rt.au3_desktop().matching_windows(&q, mode) {
                Ok(list) => {
                    let rows = list.len() + 1;
                    let mut data = Vec::with_capacity(rows * 2);
                    data.push(Au3Value::Int32(list.len() as i32));
                    data.push(Au3Value::String(String::new()));
                    for w in list {
                        let h = parse_hwnd_str(&w.id);
                        let title = all_wins
                            .iter()
                            .find(|wi| wi.id as usize == h)
                            .map(|wi| wi.title.clone())
                            .unwrap_or_default();
                        data.push(Au3Value::String(title));
                        data.push(Au3Value::HWnd(h));
                    }
                    Ok(Au3Value::Array(Box::new(Au3Array::from_2d(rows, 2, data))))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Array(Box::new(Au3Array::from_2d(
                        1,
                        2,
                        vec![Au3Value::Int32(0), Au3Value::String(String::new())],
                    ))))
                }
            }
        }
        "winmove" => {
            need_args("WinMove", args, 4, 7, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let x = args[2].to_i64();
                let y = args[3].to_i64();
                let width = args.get(4).map(|v| v.to_i64()).unwrap_or(-1);
                let height = args.get(5).map(|v| v.to_i64()).unwrap_or(-1);
                let _ = eng.rt.au3_desktop().move_window(&w, x, y, width, height);
                Ok(Au3Value::HWnd(w.id as usize))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winsetontop" => {
            need_args("WinSetOnTop", args, 3, 3, line)?;
            let on = args[2].to_i64() != 0;
            if let Some(w) = find_first_window(&args[0], eng) {
                let ok = eng.rt.au3_desktop().set_always_on_top(&w, on).is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winsetstate" => {
            need_args("WinSetState", args, 3, 3, line)?;
            let flag = args[2].to_i64();
            let state = match flag {
                0 => "hide",
                2 | 6 | 7 => "minimize",
                3 => "maximize",
                9 => "restore",
                _ => "show",
            };
            if let Some(w) = find_first_window(&args[0], eng) {
                let ok = eng.rt.au3_desktop().set_window_state(&w, state).is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winsettrans" => {
            need_args("WinSetTrans", args, 3, 3, line)?;
            let alpha = args[2].to_i64();
            if let Some(w) = find_first_window(&args[0], eng) {
                let ok = eng.rt.au3_desktop().set_window_alpha(&w, alpha).is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winflash" => {
            need_args("WinFlash", args, 1, 4, line)?;
            Ok(Au3Value::Int32(1))
        }
        "winmenuselectitem" => {
            need_args("WinMenuSelectItem", args, 3, 9, line)?;
            if let Some(w) = find_first_window(&args[0], eng) {
                let items: Vec<String> = args[2..].iter().map(|v| v.to_au3_string()).collect();
                let ok = eng
                    .rt
                    .au3_desktop()
                    .window_menu_select(w.id as u64, &items)
                    .is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "winminimizeall" => {
            let _ = eng.rt.au3_desktop().minimize_all_windows(false);
            Ok(Au3Value::Int32(0))
        }
        "winminimizeallundo" => {
            let _ = eng.rt.au3_desktop().minimize_all_windows(true);
            Ok(Au3Value::Int32(0))
        }
        "winwait" | "winwaitactive" | "winwaitclose" | "winwaitnotactive" => {
            need_args(lower, args, 1, 3, line)?;
            let (q, mode) = resolve_win_query(&args[0], eng);
            let timeout_ms = args
                .get(2)
                .map(|v| (v.to_f64().max(0.0) * 1000.0) as u64)
                .unwrap_or(500);
            let what = match lower {
                "winwaitactive" => WaitFor::Active,
                "winwaitclose" => WaitFor::Close,
                "winwaitnotactive" => WaitFor::NotActive,
                _ => WaitFor::Present,
            };
            match eng
                .rt
                .au3_desktop()
                .window_wait(&q, mode, what, timeout_ms, &[])
            {
                Ok(Some(id)) => {
                    if matches!(what, WaitFor::Close | WaitFor::NotActive) {
                        Ok(Au3Value::Int32(1))
                    } else {
                        Ok(Au3Value::HWnd(parse_hwnd_str(&id)))
                    }
                }
                _ => Ok(Au3Value::Int32(0)),
            }
        }

        // ---- Controls (17 functions) ----
        "controlclick" => {
            need_args("ControlClick", args, 3, 7, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            let ctrl = args[2].to_au3_string();
            let ok = matches!(
                eng.rt.au3_desktop().control_click(&ctrl, &q),
                Ok(ControlEdit::Done)
            );
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "controlfocus" => {
            need_args("ControlFocus", args, 3, 3, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            let ctrl = args[2].to_au3_string();
            let ok = matches!(
                eng.rt.au3_desktop().control_focus(&ctrl, &q),
                Ok(ControlEdit::Done)
            );
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "controlgetfocus" => {
            need_args("ControlGetFocus", args, 1, 2, line)?;
            if let Some(w) = find_first_window(&args[0], eng)
                && let Ok(Some(cls)) = eng
                    .rt
                    .au3_desktop()
                    .window_focused_control(w.id as u64)
            {
                return Ok(Au3Value::String(cls));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "controlgethandle" => {
            need_args("ControlGetHandle", args, 3, 3, line)?;
            let ctrl = args[2].to_au3_string();
            if let Some(w) = find_first_window(&args[0], eng)
                && let Ok(Some(ch)) = eng
                    .rt
                    .au3_desktop()
                    .resolve_control_hwnd(w.id as u64, &ctrl)
            {
                return Ok(Au3Value::HWnd(ch as usize));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::HWnd(0))
        }
        "controlgetpos" => {
            need_args("ControlGetPos", args, 3, 3, line)?;
            let ctrl = args[2].to_au3_string();
            if let Some(w) = find_first_window(&args[0], eng) {
                let wh = w.id as u64;
                if let Ok(Some(ch)) = eng.rt.au3_desktop().resolve_control_hwnd(wh, &ctrl)
                    && let Ok((x, y, wi, hi)) = eng.rt.au3_desktop().window_control_pos(wh, ch)
                {
                    return Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                        Au3Value::Int32(x as i32),
                        Au3Value::Int32(y as i32),
                        Au3Value::Int32(wi as i32),
                        Au3Value::Int32(hi as i32),
                    ]))));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "controlgettext" => {
            need_args("ControlGetText", args, 3, 3, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            let ctrl = args[2].to_au3_string();
            match eng.rt.au3_desktop().control_text(&ctrl, &q) {
                Ok(ControlAnswer::Found(t)) => Ok(Au3Value::String(t)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "controlsettext" => {
            need_args("ControlSetText", args, 4, 5, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            let ctrl = args[2].to_au3_string();
            let text = args[3].to_au3_string();
            let ok = matches!(
                eng.rt.au3_desktop().control_set_text(&ctrl, &q, &text),
                Ok(ControlEdit::Done)
            );
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "controlsend" => {
            need_args("ControlSend", args, 4, 5, line)?;
            let (q, _) = resolve_win_query(&args[0], eng);
            let ctrl = args[2].to_au3_string();
            let text = args[3].to_au3_string();
            let ok = matches!(
                eng.rt.au3_desktop().control_send_text(&ctrl, &q, &text),
                Ok(ControlEdit::Done)
            );
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "controlmove" => {
            need_args("ControlMove", args, 5, 7, line)?;
            let ctrl = args[2].to_au3_string();
            if let Some(w) = find_first_window(&args[0], eng) {
                let wh = w.id as u64;
                if let Ok(Some(ch)) = eng.rt.au3_desktop().resolve_control_hwnd(wh, &ctrl) {
                    let ok = eng
                        .rt
                        .au3_desktop()
                        .control_move_hwnd(
                            wh,
                            ch,
                            Some(args[3].to_i64()),
                            Some(args[4].to_i64()),
                            args.get(5).map(|v| v.to_i64()),
                            args.get(6).map(|v| v.to_i64()),
                        )
                        .is_ok();
                    return Ok(Au3Value::Int32(if ok { 1 } else { 0 }));
                }
            }
            Ok(Au3Value::Int32(0))
        }
        "controlcommand" => {
            need_args("ControlCommand", args, 4, 5, line)?;
            let ctrl = args[2].to_au3_string();
            let cmd = args[3].to_au3_string();
            let extra = args.get(4).map(|v| v.to_au3_string()).unwrap_or_default();
            if let Some(w) = find_first_window(&args[0], eng) {
                let wh = w.id as u64;
                if let Ok(Some(ch)) = eng.rt.au3_desktop().resolve_control_hwnd(wh, &ctrl)
                    && eng
                        .rt
                        .au3_desktop()
                        .control_command_hwnd(ch, &cmd, &extra)
                        .is_ok()
                {
                    return Ok(Au3Value::Int32(1));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "controldisable" | "controlenable" | "controlhide" | "controlshow" => {
            need_args(lower, args, 3, 3, line)?;
            let ctrl = args[2].to_au3_string();
            if let Some(w) = find_first_window(&args[0], eng) {
                let wh = w.id as u64;
                if let Ok(Some(ch)) = eng.rt.au3_desktop().resolve_control_hwnd(wh, &ctrl) {
                    let sub = match lower {
                        "controldisable" => "Disable",
                        "controlenable" => "Enable",
                        "controlhide" => "Hide",
                        _ => "Show",
                    };
                    let ok = eng
                        .rt
                        .au3_desktop()
                        .control_command_hwnd(ch, sub, "")
                        .is_ok();
                    return Ok(Au3Value::Int32(if ok { 1 } else { 0 }));
                }
            }
            Ok(Au3Value::Int32(0))
        }
        "controllistview" | "controltreeview" => {
            need_args(lower, args, 4, 6, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "statusbargettext" => {
            need_args("StatusbarGetText", args, 1, 3, line)?;
            let part = args.get(2).map(|v| v.to_i64()).unwrap_or(1);
            if let Some(w) = find_first_window(&args[0], eng)
                && let Ok(txt) = eng
                    .rt
                    .au3_desktop()
                    .window_status_bar_text(w.id as u64, part)
            {
                return Ok(Au3Value::String(txt));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }

        // ---- Processes & Stdio ----
        "run" | "runas" => {
            need_args(lower, args, 1, 8, line)?;
            let (cmd, wdir, opt_flag) = if lower == "runas" {
                (
                    args.get(4).map(|v| v.to_au3_string()).unwrap_or_default(),
                    args.get(5).map(|v| v.to_au3_string()).unwrap_or_default(),
                    args.get(7).map(|v| v.to_i64()).unwrap_or(0),
                )
            } else {
                (
                    args[0].to_au3_string(),
                    args.get(1).map(|v| v.to_au3_string()).unwrap_or_default(),
                    args.get(3).map(|v| v.to_i64()).unwrap_or(0),
                )
            };
            // When stdout/stderr capture flags ($STDOUT_CHILD=2, $STDERR_CHILD=4, $STDERR_MERGED=8)
            // are requested, capture output via `run_with_pid` into `proc_streams`.
            if (opt_flag & (2 | 4 | 8)) != 0 {
                match eng.rt.au3_desktop().run_with_pid(&cmd, &wdir) {
                    Ok((_code, stdout, stderr, pid)) => {
                        let actual_pid = if pid != 0 { pid } else { eng.alloc_synthetic_pid() };
                        let merged_out = if (opt_flag & 8) != 0 {
                            format!("{stdout}{stderr}")
                        } else {
                            stdout
                        };
                        eng.proc_streams.insert(
                            actual_pid,
                            Au3ProcStream {
                                stdout: merged_out,
                                stderr,
                                stdout_eof: false,
                                stderr_eof: false,
                            },
                        );
                        Ok(Au3Value::Int32(actual_pid as i32))
                    }
                    Err(_) => {
                        eng.set_error(1, 0);
                        Ok(Au3Value::Int32(0))
                    }
                }
            } else {
                match eng.rt.au3_desktop().launch(&cmd, &wdir) {
                    Ok(pid) => Ok(Au3Value::Int32(pid as i32)),
                    Err(_) => {
                        eng.set_error(1, 0);
                        Ok(Au3Value::Int32(0))
                    }
                }
            }
        }
        "runwait" | "runaswait" => {
            need_args(lower, args, 1, 8, line)?;
            let (cmd, wdir) = if lower == "runaswait" {
                (
                    args.get(4).map(|v| v.to_au3_string()).unwrap_or_default(),
                    args.get(5).map(|v| v.to_au3_string()).unwrap_or_default(),
                )
            } else {
                (
                    args[0].to_au3_string(),
                    args.get(1).map(|v| v.to_au3_string()).unwrap_or_default(),
                )
            };
            match eng.rt.au3_desktop().run_and_wait(&cmd, &wdir) {
                Ok((_pid, code, _out, _err)) => Ok(Au3Value::Int32(code)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "shellexecute" => {
            need_args("ShellExecute", args, 1, 5, line)?;
            let file = args[0].to_au3_string();
            let params = args.get(1).map(|v| v.to_au3_string()).unwrap_or_default();
            let wdir = args.get(2).map(|v| v.to_au3_string()).unwrap_or_default();
            let cmd = if params.is_empty() {
                file
            } else {
                format!("{file} {params}")
            };
            match eng.rt.au3_desktop().launch(&cmd, &wdir) {
                Ok(pid) => Ok(Au3Value::Int32(pid as i32)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "shellexecutewait" => {
            need_args("ShellExecuteWait", args, 1, 5, line)?;
            let file = args[0].to_au3_string();
            let params = args.get(1).map(|v| v.to_au3_string()).unwrap_or_default();
            let wdir = args.get(2).map(|v| v.to_au3_string()).unwrap_or_default();
            let cmd = if params.is_empty() {
                file
            } else {
                format!("{file} {params}")
            };
            match eng.rt.au3_desktop().run_and_wait(&cmd, &wdir) {
                Ok((_pid, code, _, _)) => Ok(Au3Value::Int32(code)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "stdoutread" | "stderrread" => {
            need_args(lower, args, 1, 3, line)?;
            let pid = args[0].to_i64() as u32;
            let peek = args.get(1).map(|v| v.to_bool()).unwrap_or(false);
            let binary = args.get(2).map(|v| v.to_bool()).unwrap_or(false);
            if let Some(stream) = eng.proc_streams.get_mut(&pid) {
                let (buf, eof) = if lower == "stdoutread" {
                    (&mut stream.stdout, &mut stream.stdout_eof)
                } else {
                    (&mut stream.stderr, &mut stream.stderr_eof)
                };
                if *eof && buf.is_empty() {
                    eng.set_error(-1, 0);
                    return Ok(if binary {
                        Au3Value::Binary(Vec::new())
                    } else {
                        Au3Value::String(String::new())
                    });
                }
                let data = if peek {
                    buf.clone()
                } else {
                    *eof = true;
                    core::mem::take(buf)
                };
                eng.extended_code = data.len() as i32;
                Ok(if binary {
                    Au3Value::Binary(data.into_bytes())
                } else {
                    Au3Value::String(data)
                })
            } else {
                eng.set_error(-1, 0);
                Ok(Au3Value::String(String::new()))
            }
        }
        "stdinwrite" => {
            need_args("StdinWrite", args, 1, 2, line)?;
            let data = args.get(1).map(|v| v.to_au3_string()).unwrap_or_default();
            Ok(Au3Value::Int32(data.len() as i32))
        }
        "stdioclose" => {
            need_args("StdioClose", args, 1, 1, line)?;
            let pid = args[0].to_i64() as u32;
            eng.proc_streams.remove(&pid);
            Ok(Au3Value::Int32(1))
        }
        "processexists" => {
            need_args("ProcessExists", args, 1, 1, line)?;
            let proc = args[0].to_au3_string();
            let pid = eng.rt.au3_desktop().process_exist(Some(&proc)).unwrap_or(0);
            Ok(Au3Value::Int32(pid as i32))
        }
        "processclose" => {
            need_args("ProcessClose", args, 1, 1, line)?;
            let proc = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().process_close(&proc).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "processwait" => {
            need_args("ProcessWait", args, 1, 2, line)?;
            let proc = args[0].to_au3_string();
            let timeout = args.get(1).map(|v| v.to_f64());
            let pid = eng.rt.au3_desktop().process_wait(&proc, timeout).unwrap_or(0);
            Ok(Au3Value::Int32(pid as i32))
        }
        "processwaitclose" => {
            need_args("ProcessWaitClose", args, 1, 2, line)?;
            let proc = args[0].to_au3_string();
            let timeout = args.get(1).map(|v| v.to_f64());
            let ok = eng.rt.au3_desktop().process_wait_close(&proc, timeout).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "processsetpriority" => {
            need_args("ProcessSetPriority", args, 2, 2, line)?;
            let proc = args[0].to_au3_string();
            let prio = match args[1].to_i64() {
                0 => "Low",
                1 => "BelowNormal",
                2 => "Normal",
                3 => "AboveNormal",
                4 => "High",
                5 => "Realtime",
                _ => "Normal",
            };
            let ok = eng
                .rt
                .au3_desktop()
                .process_set_priority(prio, Some(&proc))
                .is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "processlist" => {
            need_args("ProcessList", args, 0, 1, line)?;
            Ok(Au3Value::Array(Box::new(Au3Array::from_2d(
                1,
                2,
                vec![Au3Value::Int32(0), Au3Value::String(String::new())],
            ))))
        }
        "processgetstats" => {
            need_args("ProcessGetStats", args, 0, 2, line)?;
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                Au3Value::Int32(0),
                Au3Value::Int32(0),
            ]))))
        }

        // ---- Sound & System ----
        "beep" => {
            need_args("Beep", args, 0, 2, line)?;
            let freq = args.first().map(|v| v.to_f64()).unwrap_or(500.0);
            let dur = args.get(1).map(|v| v.to_i64().max(0) as u64).unwrap_or(1000);
            let _ = eng.rt.au3_desktop().sound_beep(freq, dur);
            Ok(Au3Value::Int32(1))
        }
        "soundplay" => {
            need_args("SoundPlay", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().sound_play(&path).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "soundsetwavevolume" => {
            need_args("SoundSetWaveVolume", args, 1, 1, line)?;
            let vol = args[0].to_f64();
            let ok = eng.rt.au3_desktop().sound_set_volume("", "", vol).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "shutdown" => {
            need_args("Shutdown", args, 1, 1, line)?;
            let flags = args[0].to_i64();
            let ok = eng.rt.au3_desktop().shutdown(flags).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "memgetstats" => {
            need_args("MemGetStats", args, 0, 0, line)?;
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                Au3Value::Int32(0); 7
            ]))))
        }
        "break" => {
            need_args("Break", args, 1, 1, line)?;
            Ok(Au3Value::Int32(1))
        }

        _ => Err(err(format!("Unimplemented AutoIt desktop built-in: {lower}"), line)),
    }
}
