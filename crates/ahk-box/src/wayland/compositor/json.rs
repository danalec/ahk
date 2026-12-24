//! Minimal JSON parsing helpers shared by Wayland compositor IPC parsers.

use ahk::desktop::WindowGeometry;

pub(super) fn top_level_json_objects(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    let mut start = None;
    for (idx, ch) in raw.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0
                    && let Some(s) = start.take() {
                        out.push(&raw[s..=idx]);
                    }
            }
            _ => {}
        }
    }
    out
}

pub(super) fn json_field_rest<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    Some(rest.strip_prefix(':')?.trim_start())
}

pub(super) fn json_string_field(block: &str, key: &str) -> Option<String> {
    let rest = json_field_rest(block, key)?.strip_prefix('"')?;
    let mut out = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

pub(super) fn json_int_field(block: &str, key: &str) -> Option<i64> {
    let rest = json_field_rest(block, key)?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

pub(super) fn json_float_field(block: &str, key: &str) -> Option<f64> {
    let rest = json_field_rest(block, key)?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-' && c != '.')
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

pub(super) fn json_int_pair(block: &str, key: &str) -> Option<(i64, i64)> {
    let rest = json_field_rest(block, key)?.strip_prefix('[')?;
    let end = rest.find(']')?;
    let mut nums = rest[..end]
        .split(',')
        .filter_map(|p| p.trim().parse::<i64>().ok());
    Some((nums.next()?, nums.next()?))
}

pub(super) fn json_rect_object(block: &str, key: &str) -> Option<WindowGeometry> {
    let rest = json_field_rest(block, key)?.strip_prefix('{')?;
    let end = rest.find('}')?;
    let inner = &rest[..end];
    Some(WindowGeometry {
        x: json_int_field(inner, "x")?,
        y: json_int_field(inner, "y")?,
        width: json_int_field(inner, "width")?,
        height: json_int_field(inner, "height")?,
    })
}

pub(super) fn json_bool_field(block: &str, key: &str) -> Option<bool> {
    let rest = json_field_rest(block, key)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub(super) fn parse_two_ints(raw: &str) -> Option<(i64, i64)> {
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() || (ch == '-' && cur.is_empty()) {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<i64>() {
                nums.push(v);
            }
            cur.clear();
        }
    }
    if !cur.is_empty()
        && let Ok(v) = cur.parse::<i64>() {
            nums.push(v);
        }
    if nums.len() >= 2 {
        Some((nums[0], nums[1]))
    } else {
        None
    }
}

pub(super) fn extract_first_quoted(raw: &str) -> Option<String> {
    let quote = if raw.contains('\'') { '\'' } else { '"' };
    raw.split(quote).nth(1).map(|s| s.to_string())
}

