//! Dialect-neutral GUI option string & WinSetRegion string parsers.
//!
//! Shared by both `classes::gui` / `builtins::win_controls` and `v1::families` / `v1::windows`.

use alloc::string::{String, ToString};

use crate::desktop::{
    AutoPos, TheCoordinate, ThePlaceOfTheV1, TheSize, TheStyleOfTheV1, WindowRegion,
    WindowRegionKind,
};

/// Parse a `WinSetRegion` / `WinSet, Region` option string into a [`WindowRegion`].
pub fn parse_window_region(text: &str) -> Option<WindowRegion> {
    let text = text.trim();
    if text.is_empty() {
        return Some(WindowRegion::default());
    }
    let mut region = WindowRegion::default();
    let mut width: Option<i64> = None;
    let mut height: Option<i64> = None;
    let mut radius: Option<(i64, i64)> = None;
    let mut ellipse = false;
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let first = rest.chars().next()?;
        if first.is_ascii_digit() || first == '-' || first == '+' {
            let dash = rest[1..].find('-')? + 1;
            let x = rest[..dash].parse::<i64>().ok()?;
            let after = &rest[dash + 1..];
            let end = after
                .find(|character: char| !character.is_ascii_digit() && character != '-')
                .unwrap_or(after.len());
            let y = after[..end].parse::<i64>().ok()?;
            region.points.push((x, y));
            rest = &after[end..];
            continue;
        }
        let letter = first.to_ascii_uppercase();
        let after = &rest[first.len_utf8()..];
        match letter {
            'E' => {
                ellipse = true;
                rest = after;
            }
            'R' => {
                let (w, h, tail) = the_two_numbers_of_the_corner(after)?;
                radius = Some((w, h));
                rest = tail;
            }
            'W' => {
                if after.get(..3).is_some_and(|h| h.eq_ignore_ascii_case("ind")) {
                    region.winding = true;
                    rest = &after[3..];
                    continue;
                }
                let (number, tail) = the_number_of_the_region_option(after)?;
                width = Some(number);
                rest = tail;
            }
            'H' => {
                let (number, tail) = the_number_of_the_region_option(after)?;
                height = Some(number);
                rest = tail;
            }
            _ => return None,
        }
    }
    if region.points.is_empty() {
        return None;
    }
    let (x, y) = region.points[0];
    region.x = x;
    region.y = y;
    if let (Some(width), Some(height)) = (width, height) {
        region.width = width;
        region.height = height;
    }
    if let Some((radius_x, radius_y)) = radius {
        region.radius_x = radius_x;
        region.radius_y = radius_y;
        region.kind = WindowRegionKind::RoundedRectangle;
    } else if ellipse {
        region.kind = WindowRegionKind::Ellipse;
    } else if width.is_some() && height.is_some() {
        region.kind = WindowRegionKind::Rectangle;
    } else {
        region.kind = WindowRegionKind::Polygon;
    }
    Some(region)
}

fn the_two_numbers_of_the_corner(text: &str) -> Option<(i64, i64, &str)> {
    let (first, tail) = the_number_of_the_region_option(text)?;
    let tail = tail.trim_start().strip_prefix('-')?;
    let (second, tail) = the_number_of_the_region_option(tail)?;
    Some((first, second, tail))
}

fn the_number_of_the_region_option(text: &str) -> Option<(i64, &str)> {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with('-'));
    let digits = text[sign..]
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len() - sign);
    let end = sign + digits;
    let number = text[..end].parse::<i64>().ok()?;
    Some((number, &text[end..]))
}

/// Centering flags parsed from `Show` options (`(horizontal, vertical)`).
pub fn gui_show_center(options: &str) -> (bool, bool) {
    let mut horizontal = false;
    let mut vertical = false;
    for word in options.split_whitespace() {
        match word.to_ascii_lowercase().as_str() {
            "center" => {
                horizontal = true;
                vertical = true;
            }
            "xcenter" => horizontal = true,
            "ycenter" => vertical = true,
            _ => {}
        }
    }
    (horizontal, vertical)
}

/// Display mode requested in `Gui, Show` / `Gui.Show` options.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GuiShowMode {
    Show,
    ShowWithoutActivating,
    Hide,
    Minimize,
    Maximize,
    Restore,
}

/// Parse display mode (`Maximize`, `Minimize`, `Restore`, `Hide`, `NA`/`NoActivate`).
pub fn gui_show_mode(options: &str) -> GuiShowMode {
    let mut mode = GuiShowMode::Show;
    for word in options.split_whitespace() {
        match word.to_ascii_lowercase().as_str() {
            "maximize" => mode = GuiShowMode::Maximize,
            "minimize" => mode = GuiShowMode::Minimize,
            "restore" => mode = GuiShowMode::Restore,
            "hide" => mode = GuiShowMode::Hide,
            "noactivate" | "na" => mode = GuiShowMode::ShowWithoutActivating,
            _ => {}
        }
    }
    mode
}

/// Extract the bound variable name (`vName`) from control options.
pub fn gui_variable_option(options: &str) -> String {
    for word in options.split_whitespace() {
        let Some(name) = word.strip_prefix('v').or_else(|| word.strip_prefix('V')) else {
            continue;
        };
        if !name.is_empty() && !name.starts_with('+') {
            return name.to_string();
        }
    }
    String::new()
}

/// Extract `(x, y, width, height)` from `Show` options.
pub fn gui_show_placement(options: &str) -> (Option<i64>, Option<i64>, Option<i64>, Option<i64>) {
    let mut x = None;
    let mut y = None;
    let mut width = None;
    let mut height = None;
    for word in options.split_whitespace() {
        let Some(letter) = word.chars().next() else {
            continue;
        };
        let rest = &word[letter.len_utf8()..];
        let Some(value) = show_option_number(rest) else {
            continue;
        };
        match letter.to_ascii_lowercase() {
            'w' => width = Some(value),
            'h' => height = Some(value),
            'x' => x = Some(value),
            'y' => y = Some(value),
            _ => {}
        }
    }
    (x, y, width, height)
}

fn show_option_number(text: &str) -> Option<i64> {
    let first = text.chars().next()?;
    if !(first.is_ascii_digit() || first == '-' || first == '+') {
        return None;
    }
    Some(leading_signed_int(text))
}

/// Parse control placement (`x`, `y`, `w`, `h`, `r`, `Section`, AHK_H `AX*`) from `Add` options.
pub fn gui_add_placement(options: &str, kind: &str) -> ThePlaceOfTheV1 {
    let mut place = ThePlaceOfTheV1::default();
    for word in options.split_whitespace() {
        let word = word
            .strip_prefix('+')
            .or_else(|| word.strip_prefix('-'))
            .unwrap_or(word);
        let Some(letter) = word.chars().next() else {
            continue;
        };
        if is_named_control_option(word, kind) {
            continue;
        }
        let rest = &word[letter.len_utf8()..];
        match letter.to_ascii_lowercase() {
            'x' => {
                if let Some(coordinate) = parse_coordinate(rest) {
                    place.x = Some(coordinate);
                }
            }
            'y' => {
                if let Some(coordinate) = parse_coordinate(rest) {
                    place.y = Some(coordinate);
                }
            }
            'w' => {
                if let Some(size) = parse_size(rest) {
                    place.width = Some(size);
                }
            }
            'h' => {
                if let Some(size) = parse_size(rest) {
                    place.height = Some(size);
                }
            }
            'r' => {
                if let Ok(rows) = rest.parse::<i64>()
                    && rows > 0
                {
                    place.rows = Some(rows);
                }
            }
            's' if rest.eq_ignore_ascii_case("ection") => {
                place.section = true;
            }
            'a' => {
                apply_ahk_h_auto_pos(&mut place.auto_pos, word);
            }
            _ => {}
        }
    }
    place
}

fn apply_ahk_h_auto_pos(auto_pos: &mut AutoPos, word: &str) {
    let lower = word.to_ascii_lowercase();
    let parse_factor = |tail: &str| -> Option<f64> {
        if tail.is_empty() {
            return Some(1.0);
        }
        if let Some((num, den)) = tail.split_once('/') {
            let n = num.parse::<f64>().ok()?;
            let d = den.parse::<f64>().ok()?;
            if d == 0.0 {
                return None;
            }
            return Some(n / d);
        }
        tail.parse::<f64>().ok()
    };
    type AutoPosSetter = fn(&mut AutoPos, f64);
    let prefixes: [(&str, AutoPosSetter); 14] = [
        ("axp", |a, v| a.axp = Some(v)),
        ("ayp", |a, v| a.ayp = Some(v)),
        ("axa", |a, v| a.axa = Some(v)),
        ("aya", |a, v| a.aya = Some(v)),
        ("awa", |a, v| a.awa = Some(v)),
        ("aha", |a, v| a.aha = Some(v)),
        ("axr", |a, v| a.axr = Some(v)),
        ("ayr", |a, v| a.ayr = Some(v)),
        ("awr", |a, v| a.awr = Some(v)),
        ("ahr", |a, v| a.ahr = Some(v)),
        ("ax", |a, v| a.ax = Some(v)),
        ("ay", |a, v| a.ay = Some(v)),
        ("aw", |a, v| a.aw = Some(v)),
        ("ah", |a, v| a.ah = Some(v)),
    ];
    for (prefix, setter) in prefixes {
        if let Some(tail) = lower.strip_prefix(prefix)
            && let Some(factor) = parse_factor(tail)
        {
            setter(auto_pos, factor);
            return;
        }
    }
}

fn is_named_control_option(word: &str, kind: &str) -> bool {
    let word = word.to_ascii_lowercase();
    if word.starts_with("hwnd") || word.starts_with("hscroll") || word.starts_with("hidden") {
        return true;
    }
    if word == "wrap" {
        return true;
    }
    if word == "hdr" {
        return kind == "listview";
    }
    if word == "horz" {
        return kind == "updown";
    }
    false
}

const BS_MULTILINE: u32 = 0x2000;

/// Parse style flags, colors, icons, ranges, and g-labels from `Add` options.
pub fn gui_add_style(options: &str, kind: &str, text: &str) -> TheStyleOfTheV1 {
    let mut style = TheStyleOfTheV1::default();
    for word in options.split_whitespace() {
        let (adding, digits) = match word.as_bytes().first() {
            Some(b'+') => (true, &word[1..]),
            Some(b'-') => (false, &word[1..]),
            _ => (true, word),
        };
        if digits.len() > 4 && digits.get(..4).is_some_and(|h| h.eq_ignore_ascii_case("icon")) {
            if let Ok(number) = digits[4..].parse::<u32>() {
                style.icon = Some(number);
            }
            continue;
        }
        if digits.get(..7).is_some_and(|h| h.eq_ignore_ascii_case("checked")) {
            let rest = &digits[7..];
            if rest.eq_ignore_ascii_case("gray") {
                style.checked = Some(if adding { 2 } else { 0 });
                if kind == "checkbox" && adding {
                    style.add |= 0x0006;
                    style.remove |= 0x0001;
                }
            } else if rest.is_empty() {
                style.checked = Some(if adding { 1 } else { 0 });
            } else if let Ok(number) = rest.parse::<i64>() {
                style.checked = Some(if number == -1 { 2 } else { number });
            }
            continue;
        }
        if digits.len() > 6 && digits.get(..6).is_some_and(|h| h.eq_ignore_ascii_case("choose")) {
            if let Ok(number) = digits[6..].parse::<i64>() {
                style.choose = Some(number);
            }
            continue;
        }
        if digits.len() > 5 && digits.get(..5).is_some_and(|h| h.eq_ignore_ascii_case("range")) {
            if let Some(parsed) = parse_range_bounds(&digits[5..]) {
                style.range = Some(parsed);
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("altsubmit") {
            style.alt_submit = adding;
            continue;
        }
        if adding
            && digits.len() > 10
            && digits.get(..10).is_some_and(|h| h.eq_ignore_ascii_case("background"))
        {
            let rest = &digits[10..];
            if rest.eq_ignore_ascii_case("default") {
                style.background = None;
                continue;
            }
            if let Some(rgb) = parse_ahk_rgb_color(rest) {
                style.background = Some(rgb);
                continue;
            }
        }
        if adding && digits.len() > 1 && (digits.starts_with('c') || digits.starts_with('C')) {
            let rest = &digits[1..];
            if rest.eq_ignore_ascii_case("default") {
                style.text_color = None;
                continue;
            }
            if let Some(rgb) = parse_ahk_rgb_color(rest) {
                style.text_color = Some(rgb);
                continue;
            }
        }
        if digits.eq_ignore_ascii_case("readonly") && kind == "edit" {
            const ES_READONLY: u32 = 0x0800;
            if adding {
                style.add |= ES_READONLY;
            } else {
                style.remove |= ES_READONLY;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("vscroll") {
            const WS_VSCROLL: u32 = 0x0020_0000;
            if adding {
                style.add |= WS_VSCROLL;
            } else {
                style.remove |= WS_VSCROLL;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("hscroll") {
            const WS_HSCROLL: u32 = 0x0010_0000;
            if adding {
                style.add |= WS_HSCROLL;
            } else {
                style.remove |= WS_HSCROLL;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("scroll") {
            const WS_SCROLL_BOTH: u32 = 0x0030_0000;
            if adding {
                style.add |= WS_SCROLL_BOTH;
            } else {
                style.remove |= WS_SCROLL_BOTH;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("hide") || digits.eq_ignore_ascii_case("hidden") {
            const WS_VISIBLE: u32 = 0x1000_0000;
            if adding {
                style.remove |= WS_VISIBLE;
            } else {
                style.add |= WS_VISIBLE;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("disabled") {
            const WS_DISABLED: u32 = 0x0800_0000;
            if adding {
                style.add |= WS_DISABLED;
            } else {
                style.remove |= WS_DISABLED;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("tabstop") {
            const WS_TABSTOP: u32 = 0x0001_0000;
            if adding {
                style.add |= WS_TABSTOP;
            } else {
                style.remove |= WS_TABSTOP;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("border") {
            const WS_BORDER: u32 = 0x0080_0000;
            if adding {
                style.add |= WS_BORDER;
            } else {
                style.remove |= WS_BORDER;
            }
            continue;
        }
        if digits.eq_ignore_ascii_case("default") && kind == "button" {
            const BS_DEFPUSHBUTTON: u32 = 0x0001;
            if adding {
                style.add |= BS_DEFPUSHBUTTON;
            } else {
                style.remove |= BS_DEFPUSHBUTTON;
            }
            continue;
        }
        if kind == "listbox" && digits.eq_ignore_ascii_case("multi") {
            const LBS_EXTENDEDSEL: u32 = 0x0800;
            if adding {
                style.add |= LBS_EXTENDEDSEL;
            } else {
                style.remove |= LBS_EXTENDEDSEL;
            }
            continue;
        }
        if kind == "checkbox" && digits.eq_ignore_ascii_case("check3") {
            if adding {
                style.add |= 0x0006;
                style.remove |= 0x0001;
            } else {
                style.add |= 0x0001;
                style.remove |= 0x0004;
            }
            continue;
        }
        if kind == "edit" {
            if digits.eq_ignore_ascii_case("multi") {
                const ES_MULTILINE: u32 = 0x0004;
                if adding {
                    style.add |= ES_MULTILINE;
                } else {
                    style.remove |= ES_MULTILINE;
                }
                continue;
            }
            if digits.eq_ignore_ascii_case("number") {
                const ES_NUMBER: u32 = 0x2000;
                if adding {
                    style.add |= ES_NUMBER;
                } else {
                    style.remove |= ES_NUMBER;
                }
                continue;
            }
            if adding
                && (digits.starts_with('r') || digits.starts_with('R'))
                && let Ok(rows) = digits[1..].parse::<i64>()
            {
                if rows > 1 {
                    const ES_MULTILINE: u32 = 0x0004;
                    const ES_WANTRETURN: u32 = 0x1000;
                    const WS_VSCROLL: u32 = 0x0020_0000;
                    style.add |= ES_MULTILINE | ES_WANTRETURN | WS_VSCROLL;
                }
                continue;
            }
        }
        if digits.eq_ignore_ascii_case("group") {
            const WS_GROUP: u32 = 0x0002_0000;
            if adding {
                style.add |= WS_GROUP;
            } else {
                style.remove |= WS_GROUP;
            }
            continue;
        }
        if adding
            && digits.len() > 1
            && (digits.starts_with('g') || digits.starts_with('G'))
            && !digits.eq_ignore_ascii_case("group")
            && !digits.eq_ignore_ascii_case("grid")
        {
            style.glabel = digits[1..].to_string();
            if matches!(kind, "text" | "picture") {
                const SS_NOTIFY: u32 = 0x0100;
                style.add |= SS_NOTIFY;
            }
            continue;
        }
        let Some(bits) = parse_style_number(digits) else {
            continue;
        };
        if adding {
            style.add |= bits;
        } else {
            style.remove |= bits;
        }
    }
    if matches!(kind, "button" | "checkbox" | "radio") {
        let place = gui_add_placement(options, kind);
        if place.width.is_some()
            || place.height.is_some()
            || text.contains('\n')
            || text.contains('\r')
        {
            style.add |= BS_MULTILINE;
        }
    }
    style
}

fn parse_ahk_rgb_color(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex = trimmed
        .strip_prefix('#')
        .or_else(|| trimmed.strip_prefix("0x"))
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return u32::from_str_radix(hex, 16).ok();
    }
    Some(match trimmed.to_ascii_lowercase().as_str() {
        "black" => 0x000000,
        "white" => 0xFFFFFF,
        "silver" => 0xC0C0C0,
        "gray" | "grey" => 0x808080,
        "maroon" => 0x800000,
        "red" => 0xFF0000,
        "purple" => 0x800080,
        "fuchsia" | "magenta" => 0xFF00FF,
        "green" => 0x008000,
        "lime" => 0x00FF00,
        "olive" => 0x808000,
        "yellow" => 0xFFFF00,
        "navy" => 0x000080,
        "blue" => 0x0000FF,
        "teal" => 0x008080,
        "aqua" | "cyan" => 0x00FFFF,
        _ => return None,
    })
}

fn parse_range_bounds(text: &str) -> Option<(i32, i32)> {
    let dash = text
        .as_bytes()
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(i, &b)| (b == b'-').then_some(i))?;
    let min = text[..dash].parse::<i32>().ok()?;
    let max = text[dash + 1..].parse::<i32>().ok()?;
    Some((min, max))
}

fn parse_style_number(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        if digits.is_empty() || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        return u32::from_str_radix(digits, 16).ok();
    }
    if !text.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok()
}

fn is_signed_number_prefix(text: &str) -> bool {
    let bytes = text.as_bytes();
    match bytes.first() {
        Some(b) if b.is_ascii_digit() => true,
        Some(b'+' | b'-') => bytes.get(1).is_some_and(|b| b.is_ascii_digit()),
        _ => false,
    }
}

fn parse_coordinate(rest: &str) -> Option<TheCoordinate> {
    if let Some(after) = rest.strip_prefix('+') {
        if after.eq_ignore_ascii_case("m") {
            return Some(TheCoordinate::AfterThePreviousWithTheMargin);
        }
        if !is_signed_number_prefix(after) {
            return None;
        }
        return Some(TheCoordinate::AfterThePrevious(leading_signed_int(after)));
    }
    let mut characters = rest.chars();
    match characters.next() {
        Some('m') | Some('M') => {
            let tail = characters.as_str();
            if tail.is_empty() || is_signed_number_prefix(tail) {
                Some(TheCoordinate::FromTheMargin(leading_signed_int(tail)))
            } else {
                None
            }
        }
        Some('p') | Some('P') => {
            let tail = characters.as_str();
            if tail.is_empty() || is_signed_number_prefix(tail) {
                Some(TheCoordinate::FromThePrevious(leading_signed_int(tail)))
            } else {
                None
            }
        }
        Some('s') | Some('S') => {
            let tail = characters.as_str();
            if tail.is_empty() || is_signed_number_prefix(tail) {
                Some(TheCoordinate::FromTheSection(leading_signed_int(tail)))
            } else {
                None
            }
        }
        _ => {
            if is_signed_number_prefix(rest) {
                Some(TheCoordinate::Absolute(leading_signed_int(rest)))
            } else {
                None
            }
        }
    }
}

fn parse_size(rest: &str) -> Option<TheSize> {
    let mut characters = rest.chars();
    match characters.next() {
        Some('p') | Some('P') => {
            let tail = characters.as_str();
            if tail.is_empty() || is_signed_number_prefix(tail) {
                Some(TheSize::FromThePrevious(leading_signed_int(tail)))
            } else {
                None
            }
        }
        _ => {
            if is_signed_number_prefix(rest) {
                Some(TheSize::Absolute(leading_signed_int(rest)))
            } else {
                None
            }
        }
    }
}

fn leading_signed_int(text: &str) -> i64 {
    let mut characters = text.chars().peekable();
    let mut number = String::new();
    if let Some(first) = characters.peek()
        && (*first == '-' || *first == '+')
    {
        number.push(*first);
        characters.next();
    }
    while let Some(one) = characters.peek() {
        if one.is_ascii_digit() {
            number.push(*one);
            characters.next();
        } else {
            break;
        }
    }
    number.parse::<i64>().unwrap_or(0)
}

/// Normalize control kind alias (`DropDownList` -> `ddl`, `Trackbar` -> `slider`, etc.).
pub fn gui_control_kind(kind: &str) -> String {
    let kind = kind.trim().to_ascii_lowercase();
    match kind.as_str() {
        "dropdownlist" => "ddl".to_string(),
        "trackbar" => "slider".to_string(),
        "tab2" | "tab3" => "tab".to_string(),
        "pic" => "picture".to_string(),
        _ => kind,
    }
}
