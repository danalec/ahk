//! Dialect-neutral mouse and keyboard dispatch primitives.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::desktop::PlayStep;
use crate::runtime::{Runtime, RuntimeError};

/// One part of what a `Send` types.
pub enum SendPart {
    /// Text, written with the keys of the layout that carry its characters.
    Text(String),
    /// Text of the mode `{Text}` / `{Raw}`, typed as it stands.
    Characters(String),
    /// A key, with the modifiers held while it is pressed.
    Key {
        name: String,
        modifiers: Vec<String>,
    },
    /// A key that goes down and stays down.
    Down(String),
    /// A key that comes up.
    Up(String),
    /// Explicit inline pause in milliseconds (e.g. `{100}`).
    Sleep(u64),
    /// A braced `{Click ...}` sequence with optional modifiers held.
    Click {
        x: Option<i64>,
        y: Option<i64>,
        button: String,
        count: u32,
        down: Option<bool>,
        modifiers: Vec<String>,
    },
}

#[inline]
fn desktop_error(message: String, line: u32) -> RuntimeError {
    RuntimeError { message, line }
}

/// Normalize a mouse wheel name, returning `None` for non-wheel names.
pub fn the_wheel_of(button: &str) -> Option<&'static str> {
    match button.trim().to_lowercase().as_str() {
        "wheelup" | "wu" => Some("wheelup"),
        "wheeldown" | "wd" => Some("wheeldown"),
        "wheelleft" | "wl" => Some("wheelleft"),
        "wheelright" | "wr" => Some("wheelright"),
        _ => None,
    }
}

/// Map key-style mouse button names (`LButton`, `left`, `XButton1`, ...) to desktop button names.
pub fn mouse_button(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "lbutton" | "left" => Some("left"),
        "rbutton" | "right" => Some("right"),
        "mbutton" | "middle" => Some("middle"),
        "xbutton1" | "x1" => Some("x1"),
        "xbutton2" | "x2" => Some("x2"),
        _ => None,
    }
}

/// Map mouse button tokens for `MouseClickDrag`.
pub fn button_of(word: &str) -> Option<&'static str> {
    match word.to_lowercase().as_str() {
        "left" | "l" => Some("left"),
        "right" | "r" => Some("right"),
        "middle" | "m" => Some("middle"),
        "x1" => Some("x1"),
        "x2" => Some("x2"),
        _ => None,
    }
}

struct MouseSend<'a> {
    x: Option<i64>,
    y: Option<i64>,
    button: &'a str,
    count: u32,
    down: Option<bool>,
    modifiers: &'a [String],
    fallback_key: &'a str,
}

fn send_mouse_action(
    rt: &mut Runtime<'_>,
    action: &MouseSend<'_>,
    line: u32,
) -> Result<String, RuntimeError> {
    for m in action.modifiers {
        rt.desktop()
            .key_down(m)
            .map_err(|e| desktop_error(e, line))?;
    }
    let result: Result<String, String> = (|| match action.down {
        Some(true) => rt.desktop().mouse_down(action.x, action.y, action.button),
        Some(false) => rt.desktop().mouse_up(action.x, action.y, action.button),
        None => {
            if let (Some(cx), Some(cy)) = (action.x, action.y) {
                rt.desktop()
                    .click(cx, cy, action.button, action.count.max(1))
            } else {
                let mut last = String::new();
                for _ in 0..action.count.max(1) {
                    match rt.desktop().mouse_down(None, None, action.button) {
                        Ok(_) => {
                            last = rt.desktop().mouse_up(None, None, action.button)?;
                        }
                        Err(msg) if msg.contains("cannot hold a mouse button") => {
                            last = rt.desktop().press_key(action.fallback_key, &[])?;
                        }
                        Err(err) => return Err(err),
                    }
                }
                Ok(last)
            }
        }
    })();
    for m in action.modifiers.iter().rev() {
        let _ = rt.desktop().key_up(m);
    }
    result.map_err(|e| desktop_error(e, line))
}

fn parse_click_braced(inner: &str, modifiers: &mut Vec<String>) -> Option<SendPart> {
    let trimmed = inner.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower != "click"
        && !lower.starts_with("click ")
        && !lower.starts_with("click\t")
        && !lower.starts_with("click,")
    {
        return None;
    }
    let rest = trimmed[5..].trim();
    let mut button = "left".to_string();
    let mut down: Option<bool> = None;
    let mut nums: Vec<i64> = Vec::new();
    for raw in rest.split([',', ' ', '\t']) {
        let tok = raw.trim();
        if tok.is_empty() {
            continue;
        }
        match tok.to_ascii_lowercase().as_str() {
            "left" | "l" => button = "left".to_string(),
            "right" | "r" => button = "right".to_string(),
            "middle" | "m" => button = "middle".to_string(),
            "x1" => button = "x1".to_string(),
            "x2" => button = "x2".to_string(),
            "down" | "d" => down = Some(true),
            "up" | "u" => down = Some(false),
            _ => {
                if let Ok(n) = tok.parse::<i64>() {
                    nums.push(n);
                }
            }
        }
    }
    let (x, y, count) = match nums.as_slice() {
        [] => (None, None, 1),
        [c] => (None, None, (*c).max(0) as u32),
        [cx, cy] => (Some(*cx), Some(*cy), 1),
        [cx, cy, c, ..] => (Some(*cx), Some(*cy), (*c).max(0) as u32),
    };
    Some(SendPart::Click {
        x,
        y,
        button,
        count,
        down,
        modifiers: core::mem::take(modifiers),
    })
}

/// Split a `Send` specification string into parts.
pub fn split_send(text: &str, inline_sleep_braces: bool) -> Vec<SendPart> {
    let mut parts = Vec::new();
    let mut buffer = String::new();
    let mut modifiers: Vec<String> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    let mut characters = false;

    let modifier_name = |character: char| match character {
        '^' => Some("ctrl"),
        '+' => Some("shift"),
        '!' => Some("alt"),
        '#' => Some("super"),
        _ => None,
    };

    while index < chars.len() {
        if characters {
            buffer.push(chars[index]);
            index += 1;
            continue;
        }
        if let Some(name) = modifier_name(chars[index]) {
            let next = chars.get(index + 1);
            let is_literal = match next {
                None => true,
                Some(next) => next.is_whitespace(),
            };
            if !is_literal {
                modifiers.push(name.to_string());
                index += 1;
                continue;
            }
        }
        if chars[index] == '{'
            && let Some(offset) = chars[index + 1..].iter().position(|c| *c == '}')
        {
            let close = index + 1 + offset;
            let name: String = chars[index + 1..close].iter().collect();
            if !buffer.is_empty() {
                parts.push(SendPart::Text(core::mem::take(&mut buffer)));
            }
            if inline_sleep_braces
                && !name.contains(' ')
                && name.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && name.chars().nth(1).is_some()
            {
                let digits: String = name
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                modifiers.clear();
                parts.push(SendPart::Sleep(digits.parse::<u64>().unwrap_or(0)));
            } else if {
                let mut it = name.chars();
                matches!((it.next(), it.next()), (Some(c), None) if modifier_name(c).is_some())
            } {
                modifiers.clear();
                parts.push(SendPart::Text(name));
            } else if name.eq_ignore_ascii_case("text") || name.eq_ignore_ascii_case("raw") {
                modifiers.clear();
                characters = true;
            } else if crate::keys::parse_blind_directive(&name).is_some() {
                modifiers.clear();
            } else if let Some(click_part) = parse_click_braced(&name, &mut modifiers) {
                parts.push(click_part);
            } else {
                let (key, state, times) = match name.rsplit_once(' ') {
                    Some((key, "down")) => (key.to_string(), Some(true), 1),
                    Some((key, "up")) => (key.to_string(), Some(false), 1),
                    Some((key, times))
                        if !times.is_empty() && times.chars().all(|c| c.is_ascii_digit()) =>
                    {
                        (key.to_string(), None, times.parse::<usize>().unwrap_or(1))
                    }
                    _ => (name.clone(), None, 1),
                };
                match state {
                    Some(true) => {
                        modifiers.clear();
                        parts.push(SendPart::Down(key));
                    }
                    Some(false) => {
                        modifiers.clear();
                        parts.push(SendPart::Up(key));
                    }
                    None => {
                        let modifiers = core::mem::take(&mut modifiers);
                        for _ in 0..times {
                            parts.push(SendPart::Key {
                                name: key.clone(),
                                modifiers: modifiers.clone(),
                            });
                        }
                    }
                }
            }
            index = close + 1;
            continue;
        }
        if !modifiers.is_empty() {
            parts.push(SendPart::Key {
                name: chars[index].to_string(),
                modifiers: core::mem::take(&mut modifiers),
            });
            index += 1;
            continue;
        }
        buffer.push(chars[index]);
        index += 1;
    }
    if !buffer.is_empty() {
        if characters {
            parts.push(SendPart::Characters(buffer));
        } else {
            parts.push(SendPart::Text(buffer));
        }
    }
    parts
}

/// Type literal text via `desktop().type_text(text)`.
pub fn send_text_raw(
    rt: &mut Runtime<'_>,
    text: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    rt.desktop()
        .type_text(text)
        .map_err(|e| desktop_error(e, line))
}

/// Dispatch already-prepared key/text text via standard send path.
pub fn send_keys_parts(
    rt: &mut Runtime<'_>,
    text: &str,
    inline_sleep_braces: bool,
    line: u32,
) -> Result<String, RuntimeError> {
    let mut parts = Vec::new();
    for part in split_send(text, inline_sleep_braces) {
        let said = match part {
            SendPart::Text(text) => rt
                .desktop()
                .type_keys(&text)
                .map_err(|e| desktop_error(e, line))?,
            SendPart::Characters(text) => rt
                .desktop()
                .type_text(&text)
                .map_err(|e| desktop_error(e, line))?,
            SendPart::Key { name, modifiers } => {
                if let Some(wheel) = the_wheel_of(&name.to_lowercase()) {
                    for m in &modifiers {
                        rt.desktop()
                            .key_down(m)
                            .map_err(|e| desktop_error(e, line))?;
                    }
                    let wheel_res = rt.desktop().mouse_wheel(None, None, wheel, 1);
                    for m in modifiers.iter().rev() {
                        let _ = rt.desktop().key_up(m);
                    }
                    wheel_res.map_err(|e| desktop_error(e, line))?
                } else if let Some(button) = mouse_button(&name) {
                    let action = MouseSend {
                        x: None,
                        y: None,
                        button,
                        count: 1,
                        down: None,
                        modifiers: &modifiers,
                        fallback_key: &name,
                    };
                    send_mouse_action(rt, &action, line)?
                } else {
                    rt.desktop()
                        .press_key(&name, &modifiers)
                        .map_err(|e| desktop_error(e, line))?
                }
            }
            SendPart::Click {
                x,
                y,
                button,
                count,
                down,
                modifiers,
            } => {
                let action = MouseSend {
                    x,
                    y,
                    button: &button,
                    count,
                    down,
                    modifiers: &modifiers,
                    fallback_key: "LButton",
                };
                send_mouse_action(rt, &action, line)?
            }
            SendPart::Down(name) => match mouse_button(&name) {
                Some(button) => rt.desktop().mouse_down(None, None, button),
                None => rt.desktop().key_down(&name),
            }
            .map_err(|e| desktop_error(e, line))?,
            SendPart::Up(name) => match mouse_button(&name) {
                Some(button) => rt.desktop().mouse_up(None, None, button),
                None => rt.desktop().key_up(&name),
            }
            .map_err(|e| desktop_error(e, line))?,
            SendPart::Sleep(millis) => rt
                .the_run_waits_for(millis, line)
                .map(|()| String::new())
                .map_err(|failure| crate::runtime::as_error(failure, line))?,
        };
        parts.push(said);
    }
    Ok(parts.concat())
}

/// Dispatch already-prepared key/text text via `SendPlay` batching.
pub fn send_play_parts(
    rt: &mut Runtime<'_>,
    text: &str,
    inline_sleep_braces: bool,
    delay_ms: i64,
    duration_ms: i64,
    line: u32,
) -> Result<String, RuntimeError> {
    let mut parts = Vec::new();
    let mut batch: Vec<PlayStep> = Vec::new();
    let flush = |rt: &mut Runtime<'_>,
                 batch: &mut Vec<PlayStep>,
                 parts: &mut Vec<String>|
     -> Result<(), RuntimeError> {
        if batch.is_empty() {
            return Ok(());
        }
        let said = rt
            .desktop()
            .send_play(batch, delay_ms, duration_ms)
            .map_err(|e| desktop_error(e, line))?;
        batch.clear();
        parts.push(said);
        Ok(())
    };
    for part in split_send(text, inline_sleep_braces) {
        match part {
            SendPart::Text(text) | SendPart::Characters(text) => batch.push(PlayStep::Text(text)),
            SendPart::Key { name, modifiers } => {
                if modifiers.is_empty()
                    && let Some(wheel) = the_wheel_of(&name.to_lowercase())
                {
                    flush(rt, &mut batch, &mut parts)?;
                    let said = rt
                        .desktop()
                        .mouse_wheel(None, None, wheel, 1)
                        .map_err(|e| desktop_error(e, line))?;
                    parts.push(said);
                    continue;
                }
                batch.push(PlayStep::Key { name, modifiers });
            }
            SendPart::Click {
                x,
                y,
                button,
                count,
                down,
                modifiers,
            } => {
                flush(rt, &mut batch, &mut parts)?;
                let action = MouseSend {
                    x,
                    y,
                    button: &button,
                    count,
                    down,
                    modifiers: &modifiers,
                    fallback_key: "LButton",
                };
                let said = send_mouse_action(rt, &action, line)?;
                parts.push(said);
            }
            SendPart::Down(name) => {
                if let Some(button) = mouse_button(&name) {
                    flush(rt, &mut batch, &mut parts)?;
                    let said = rt
                        .desktop()
                        .mouse_down(None, None, button)
                        .map_err(|e| desktop_error(e, line))?;
                    parts.push(said);
                } else {
                    batch.push(PlayStep::Down(name));
                }
            }
            SendPart::Up(name) => {
                if let Some(button) = mouse_button(&name) {
                    flush(rt, &mut batch, &mut parts)?;
                    let said = rt
                        .desktop()
                        .mouse_up(None, None, button)
                        .map_err(|e| desktop_error(e, line))?;
                    parts.push(said);
                } else {
                    batch.push(PlayStep::Up(name));
                }
            }
            SendPart::Sleep(millis) => batch.push(PlayStep::Pause(millis)),
        }
    }
    flush(rt, &mut batch, &mut parts)?;
    Ok(parts.concat())
}

/// Execute `Click` given whitespace/comma-tokenized words.
pub fn click_words(
    rt: &mut Runtime<'_>,
    words: &[String],
    line: u32,
) -> Result<String, RuntimeError> {
    let mut place: Option<(i64, i64)> = None;
    let mut button = "left".to_string();
    let mut count = 1u32;
    let mut relative = false;
    let mut pressing: Option<bool> = None;
    let mut wheel: Option<String> = None;
    let mut at = 0usize;
    while at < words.len() {
        let word = &words[at];
        if let Ok(number) = word.parse::<f64>() {
            let next_is_a_number = words
                .get(at + 1)
                .map(|next| next.parse::<f64>().is_ok())
                .unwrap_or(false);
            if place.is_none() && next_is_a_number {
                let y = words[at + 1].parse::<f64>().unwrap_or(0.0);
                place = Some((number as i64, y as i64));
                at += 2;
                continue;
            }
            count = number.max(1.0) as u32;
            at += 1;
            continue;
        }
        match word.to_lowercase().as_str() {
            "left" | "l" => button = "left".to_string(),
            "right" | "r" => button = "right".to_string(),
            "middle" | "m" => button = "middle".to_string(),
            "x1" => button = "x1".to_string(),
            "x2" => button = "x2".to_string(),
            "rel" | "relative" => relative = true,
            "down" | "d" => pressing = Some(true),
            "up" | "u" => pressing = Some(false),
            other
                if other.starts_with("wheel")
                    || other == "wu"
                    || other == "wd"
                    || other == "wl"
                    || other == "wr" =>
            {
                wheel = Some(the_wheel_of(other).unwrap_or("wheelup").to_string());
            }
            other => {
                return Err(RuntimeError {
                    message: format!("{other} is not a part of a click."),
                    line,
                });
            }
        }
        at += 1;
    }
    let (x, y) = match place {
        Some(place) => place,
        None => rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?,
    };
    let (x, y) = if relative {
        let (pointer_x, pointer_y) = rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?;
        (x + pointer_x, y + pointer_y)
    } else {
        (x, y)
    };
    if let Some(wheel) = wheel {
        return rt
            .desktop()
            .mouse_wheel(Some(x), Some(y), &wheel, count)
            .map_err(|e| desktop_error(e, line));
    }
    if let Some(down) = pressing {
        return if down {
            rt.desktop().mouse_down(Some(x), Some(y), &button)
        } else {
            rt.desktop().mouse_up(Some(x), Some(y), &button)
        }
        .map_err(|e| desktop_error(e, line));
    }
    rt.desktop()
        .click(x, y, &button, count)
        .map_err(|e| desktop_error(e, line))
}

/// Move pointer (`relative == true` adds delta to current position).
pub fn mouse_move_raw(
    rt: &mut Runtime<'_>,
    mut x: i64,
    mut y: i64,
    relative: bool,
    line: u32,
) -> Result<String, RuntimeError> {
    if relative {
        let (here_x, here_y) = rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?;
        x += here_x;
        y += here_y;
    }
    rt.desktop()
        .move_pointer(x, y)
        .map_err(|e| desktop_error(e, line))
}

/// Perform `MouseClick` given explicit resolved parameters.
#[allow(clippy::too_many_arguments)]
pub fn mouse_click_raw(
    rt: &mut Runtime<'_>,
    spelled: &str,
    x: Option<i64>,
    y: Option<i64>,
    raw_count: f64,
    options: &str,
    relative: bool,
    move_on_zero_count: bool,
    line: u32,
) -> Result<String, RuntimeError> {
    let button = if spelled.is_empty() { "left" } else { spelled };
    let wheel = the_wheel_of(button);
    let name = match button.to_lowercase().as_str() {
        "left" | "l" => "left",
        "right" | "r" => "right",
        "middle" | "m" => "middle",
        "x1" => "x1",
        "x2" => "x2",
        _ if wheel.is_some() => "left",
        _ => {
            return Err(RuntimeError {
                message: "Parameter #1 of MouseClick is invalid.".into(),
                line,
            });
        }
    };
    let count = raw_count.max(1.0) as u32;
    let (x, y) = if relative && let (Some(dx), Some(dy)) = (x, y) {
        let (px, py) = rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?;
        (Some(px + dx), Some(py + dy))
    } else {
        (x, y)
    };
    if let Some(wheel) = wheel {
        return rt
            .desktop()
            .mouse_wheel(x, y, wheel, count)
            .map_err(|e| desktop_error(e, line));
    }
    if move_on_zero_count && raw_count == 0.0 && options.is_empty() {
        if let (Some(tx), Some(ty)) = (x, y) {
            rt.desktop()
                .move_pointer(tx, ty)
                .map_err(|e| desktop_error(e, line))?;
        }
        return Ok(String::new());
    }
    match options {
        "" => {}
        "down" | "d" => {
            return rt
                .desktop()
                .mouse_down(x, y, name)
                .map_err(|e| desktop_error(e, line));
        }
        "up" | "u" => {
            return rt
                .desktop()
                .mouse_up(x, y, name)
                .map_err(|e| desktop_error(e, line));
        }
        _ => {
            return Err(RuntimeError {
                message: "Parameter #6 of MouseClick is invalid.".into(),
                line,
            });
        }
    }
    let (x, y) = match (x, y) {
        (Some(x), Some(y)) => (x, y),
        _ => rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?,
    };
    rt.desktop()
        .click(x, y, name, count)
        .map_err(|e| desktop_error(e, line))
}

/// Perform `MouseClickDrag` from whitespace/comma-tokenized words.
pub fn mouse_click_drag_words(
    rt: &mut Runtime<'_>,
    words: &[String],
    allow_relative: bool,
    line: u32,
) -> Result<(), RuntimeError> {
    let mut at = 0usize;
    let mut button = "left".to_string();
    if let Some(word) = words.first() {
        if let Some(name) = button_of(word) {
            button = name.to_string();
            at = 1;
        } else if word.parse::<f64>().is_err() {
            return Err(RuntimeError {
                message: format!(
                    "{word} is not a button of a mouse: the tree carries the left, the right and the middle one."
                ),
                line,
            });
        }
    }
    let mut numbers: Vec<i64> = Vec::new();
    let mut relative = false;
    for word in &words[at..] {
        if allow_relative
            && numbers.len() >= 4
            && matches!(word.to_ascii_lowercase().as_str(), "r" | "rel" | "relative")
        {
            relative = true;
            continue;
        }
        match word.parse::<f64>() {
            Ok(number) => numbers.push(number as i64),
            Err(_) => {
                return Err(RuntimeError {
                    message: format!(
                        "{word} is not a part of a drag: the tree carries the two places and not the speed or the relative mode."
                    ),
                    line,
                });
            }
        }
    }
    if numbers.len() < 4 {
        return Err(RuntimeError {
            message: "a drag wants the two places: the one where the button goes down and the one where it comes up.".into(),
            line,
        });
    }
    let (mut x1, mut y1, mut x2, mut y2) = (numbers[0], numbers[1], numbers[2], numbers[3]);
    if relative {
        let (px, py) = rt
            .desktop()
            .mouse_position()
            .map_err(|e| desktop_error(e, line))?;
        x1 += px;
        y1 += py;
        x2 += x1;
        y2 += y1;
    }
    rt.desktop()
        .mouse_down(Some(x1), Some(y1), &button)
        .map_err(|e| desktop_error(e, line))?;
    rt.desktop()
        .move_pointer(x2, y2)
        .map_err(|e| desktop_error(e, line))?;
    rt.desktop()
        .mouse_up(None, None, &button)
        .map_err(|e| desktop_error(e, line))?;
    Ok(())
}

/// Raw cursor + hovered window/control query for `MouseGetPos`.
pub enum MouseControlInfo {
    Empty,
    Handle(i64),
    ClassNn(String),
}

pub struct MousePosInfo {
    pub x: i64,
    pub y: i64,
    pub window: i64,
    pub control: MouseControlInfo,
}

pub fn mouse_get_pos_raw(
    rt: &mut Runtime<'_>,
    query_window: bool,
    mode: i64,
    throw_on_cursor_err: bool,
    line: u32,
) -> Result<MousePosInfo, RuntimeError> {
    let (x, y) = match rt.desktop().mouse_position() {
        Ok(pos) => pos,
        Err(reason) => {
            if throw_on_cursor_err {
                let arguments = [
                    crate::runtime::Value::Text(reason.clone().into()),
                    crate::runtime::Value::Text("".into()),
                ];
                if let Ok(value) = crate::classes::error::construct("oserror", &arguments, rt, line)
                {
                    rt.throw_the_value(value);
                }
                return Err(desktop_error(reason, line));
            }
            if reason == "the machine did not say where the pointer is." {
                (0, 0)
            } else {
                return Err(desktop_error(reason, line));
            }
        }
    };
    let (window, control_id) = if query_window {
        rt.desktop()
            .the_window_under_the_pointer(mode)
            .map_err(|e| desktop_error(e, line))?
    } else {
        (0, 0)
    };
    let control = if control_id == 0 || control_id == window {
        MouseControlInfo::Empty
    } else if mode & 0x02 != 0 {
        MouseControlInfo::Handle(control_id)
    } else {
        let name = rt
            .desktop()
            .control_classnn_of(control_id)
            .map_err(|e| desktop_error(e, line))?;
        MouseControlInfo::ClassNn(name)
    };
    Ok(MousePosInfo {
        x,
        y,
        window,
        control,
    })
}
