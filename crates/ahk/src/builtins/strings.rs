use super::*;

// -- the text -------------------------------------------------------------------

/// `Chr`: the character with that code point.
///
/// Measured on the binary of v2.0.19: the parameter wants
/// a number and not a whole one, and the point that is not whole is the
/// one before it.
pub(crate) fn chr(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let code = number_argument(values, 0, line, "Chr")? as i64;
    // Measured on the binary of v2.0.19: a surrogate code unit
    // is a text of its own -- `StrLen(Chr(0xD83D))` is one -- and a value
    // outside Unicode is an invalid parameter.
    if !(0..=0x10FFFF).contains(&code) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "Chr"),
            line,
        });
    }
    // A surrogate is one code unit of its own, and every other code is the
    // character of it -- the pair of units of a character above the plane of
    // BMP is written by the text of it.
    let text = if (0xD800..=0xDFFF).contains(&code) {
        crate::text16::the_text_of(&[code as u16])
    } else {
        let Some(character) = char::from_u32(code as u32) else {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(1, "Chr"),
                line,
            });
        };
        character.to_string()
    };
    Ok(Value::Text(text.into()))
}

/// `Format`: a pattern with the values in it.
///
/// Measured on the binary of v2.0.19: the pattern is the one of
/// the C library, with the placeholders of the dialect. A pattern that is one
/// argument is answered as the text of it, and the arguments a placeholder
/// names are read through their references, the way the binary reads them.
pub(crate) fn format(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(first) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    if matches!(first, Value::Object(_) | Value::List(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "Format", TypeName::String, first),
            line,
        });
    }
    // A reference reads through, the way the binary reads the variable it
    // points at.
    let mut arguments = Vec::with_capacity(values.len());
    for value in values {
        arguments.push(match value {
            Value::Reference(reference) => rt
                .read_reference(reference)
                .unwrap_or_else(|| Value::Text("".into())),
            other => other.clone(),
        });
    }
    let pattern = match arguments.first() {
        Some(value @ (Value::Object(_) | Value::List(_))) => {
            return Err(RuntimeError {
                message: crate::runtime::requires(1, "Format", TypeName::String, value),
                line,
            });
        }
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    Ok(Value::Text(
        (crate::core_ops::strings::format_pattern(&pattern, &arguments, false, false, line)?)
            .into(),
    ))
}

/// `InStr`: where the needle is in the haystack.
///
/// The position counts from one, and it is zero when the needle is not
/// there at all. The third parameter is the sense of the case, the fourth is
/// the place where the search begins and the fifth is the occurrence the
/// caller wants.
///
/// Measured on the binary of v2.0.19, and read out of the
/// `BIF_InStr` of the source:
///
/// - a negative place is a place counted from the end -- `len + 1 + place`
///   -- and the search runs from the right, so `InStr("hello", "l", "On",
///   -2)` is 4; when the occurrence is not given with it, the search from
///   the right is the default;
/// - a negative occurrence is the search from the right, and the fourth
///   parameter then limits the haystack to the place it names;
/// - the matches of a search from the left do not overlap: after a match the
///   search goes on after it, so `InStr("aaaa", "aa", "On", 1, 2)` is 3 and
///   not 2;
/// - the place zero and the occurrence zero are refused, and a place or an
///   occurrence that is not a number is refused with the kind it got.
pub(crate) fn in_str(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The variant 1 is the search of the v1: the occurrences from the right
    // do not overlap, and the occurrence that is zero or less is the zero.
    let v1 = variant == 1;
    let (hay_str, hay_ascii): (&str, bool) = match values.first() {
        Some(Value::Text(s)) => (s.as_str(), s.is_ascii_fast()),
        _ => {
            let owned = text_of(_rt, values, 0);
            let ascii = owned.is_ascii();
            return in_str_owned_hay(owned, ascii, _rt, values, line, v1);
        }
    };
    let needle_owned;
    let (needle_str, needle_ascii): (&str, bool) = match values.get(1) {
        Some(Value::Text(s)) => (s.as_str(), s.is_ascii_fast()),
        _ => {
            needle_owned = text_of(_rt, values, 1);
            let ascii = needle_owned.is_ascii();
            (needle_owned.as_str(), ascii)
        }
    };
    in_str_parts(
        hay_str,
        hay_ascii,
        needle_str,
        needle_ascii,
        values,
        line,
        v1,
    )
}

#[cold]
pub(super) fn in_str_owned_hay(
    hay_owned: String,
    hay_ascii: bool,
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    v1: bool,
) -> Result<Value, RuntimeError> {
    let needle_owned;
    let (needle_str, needle_ascii): (&str, bool) = match values.get(1) {
        Some(Value::Text(s)) => (s.as_str(), s.is_ascii_fast()),
        _ => {
            needle_owned = text_of(_rt, values, 1);
            let ascii = needle_owned.is_ascii();
            (needle_owned.as_str(), ascii)
        }
    };
    in_str_parts(
        hay_owned.as_str(),
        hay_ascii,
        needle_str,
        needle_ascii,
        values,
        line,
        v1,
    )
}

#[inline(always)]
pub(super) fn has_zero_byte(x: u64) -> u64 {
    x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080
}

#[inline]
pub(super) fn find_ascii_byte2(hay: &[u8], lo: u8, hi: u8) -> Option<usize> {
    let mut i = 0;
    let lo_mask = u64::from_ne_bytes([lo; 8]);
    let hi_mask = u64::from_ne_bytes([hi; 8]);
    while i + 8 <= hay.len() {
        let word = u64::from_ne_bytes(hay[i..i + 8].try_into().unwrap());
        let hits = has_zero_byte(word ^ lo_mask) | has_zero_byte(word ^ hi_mask);
        if hits != 0 {
            #[cfg(target_endian = "little")]
            return Some(i + (hits.trailing_zeros() as usize >> 3));
            #[cfg(target_endian = "big")]
            return Some(i + (hits.leading_zeros() as usize >> 3));
        }
        i += 8;
    }
    while i < hay.len() {
        let b = hay[i];
        if b == lo || b == hi {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub(super) fn in_str_parts(
    hay_str: &str,
    hay_ascii: bool,
    needle_str: &str,
    needle_ascii: bool,
    values: &[Value],
    line: u32,
    v1: bool,
) -> Result<Value, RuntimeError> {
    if needle_str.is_empty() {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(2, "InStr"),
            line,
        });
    }
    let sense = if values.len() <= 2 {
        CaseSense::Insensitive
    } else {
        let s = case_sense(values, 2, "InStr", line)?;
        if s == CaseSense::Logical {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(3, "InStr"),
                line,
            });
        }
        s
    };
    let start_arg = values.get(3).filter(|v| !matches!(v, Value::Unset));
    let start_given = start_arg.is_some();
    let mut offset: i64 = 1;
    if let Some(value) = start_arg {
        if !is_numeric_value(value) {
            return Err(RuntimeError {
                message: crate::runtime::requires(4, "InStr", TypeName::Number, value),
                line,
            });
        }
        offset = token_to_int64(value);
        if offset == 0 {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(4, "InStr"),
                line,
            });
        }
    }
    let occ_arg = values.get(4).filter(|v| !matches!(v, Value::Unset));
    let mut occurrence: i64 = 1;
    if let Some(value) = occ_arg {
        if !is_numeric_value(value) {
            return Err(RuntimeError {
                message: crate::runtime::requires(5, "InStr", TypeName::Number, value),
                line,
            });
        }
        // The binary reads the occurrence through an `int`.
        occurrence = token_to_int64(value) as i32 as i64;
        if occurrence == 0 {
            if v1 {
                return Ok(Value::Int(0));
            }
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(5, "InStr"),
                line,
            });
        }
    }
    // Zero-alloc ASCII fast path: bytes map 1:1 to characters.
    if hay_ascii && needle_ascii {
        let hay_bytes = hay_str.as_bytes();
        let needle_bytes = needle_str.as_bytes();
        let length = hay_bytes.len() as i64;
        if offset < 0 {
            if occ_arg.is_none() {
                occurrence = -1;
            }
            offset = offset.saturating_add(length + 1);
        }
        if occurrence > 0 {
            offset = offset.saturating_sub(1);
        }
        offset = offset.clamp(0, length);
        let nlen = needle_bytes.len();
        if occurrence < 0 {
            let end = if start_given {
                offset as usize
            } else {
                hay_bytes.len()
            };
            let wanted = (-occurrence) as u64;
            let mut found = 0u64;
            if nlen <= end {
                let mut at = (end - nlen) as i64;
                while at >= 0 {
                    let position = at as usize;
                    let matched = match sense {
                        CaseSense::Sensitive => {
                            &hay_bytes[position..position + nlen] == needle_bytes
                        }
                        _ => hay_bytes[position..position + nlen].eq_ignore_ascii_case(needle_bytes),
                    };
                    if matched {
                        found += 1;
                        if found == wanted {
                            return Ok(Value::Int(position as i64 + 1));
                        }
                        if v1 {
                            at -= nlen as i64;
                            continue;
                        }
                    }
                    at -= 1;
                }
            }
            return Ok(Value::Int(0));
        }
        let mut at = offset as usize;
        if occurrence == 1 {
            if matches!(sense, CaseSense::Sensitive) {
                if let Some(pos) = hay_str[at..].find(needle_str) {
                    return Ok(Value::Int((at + pos) as i64 + 1));
                }
                return Ok(Value::Int(0));
            }
            let first_lo = needle_bytes[0].to_ascii_lowercase();
            let first_hi = needle_bytes[0].to_ascii_uppercase();
            if nlen == 1 {
                if at < hay_bytes.len()
                    && let Some(pos) = find_ascii_byte2(&hay_bytes[at..], first_lo, first_hi)
                {
                    return Ok(Value::Int((at + pos) as i64 + 1));
                }
                return Ok(Value::Int(0));
            }
            if nlen <= hay_bytes.len() {
                let limit = hay_bytes.len() - nlen;
                while at <= limit {
                    let Some(pos) = find_ascii_byte2(&hay_bytes[at..=limit], first_lo, first_hi) else {
                        break;
                    };
                    let hit = at + pos;
                    if hay_bytes[hit..hit + nlen].eq_ignore_ascii_case(needle_bytes) {
                        return Ok(Value::Int(hit as i64 + 1));
                    }
                    at = hit + 1;
                }
            }
            return Ok(Value::Int(0));
        }
        let mut count: i64 = 1;
        while at + nlen <= hay_bytes.len() {
            let matched = match sense {
                CaseSense::Sensitive => &hay_bytes[at..at + nlen] == needle_bytes,
                _ => hay_bytes[at..at + nlen].eq_ignore_ascii_case(needle_bytes),
            };
            if matched {
                if count == occurrence {
                    return Ok(Value::Int(at as i64 + 1));
                }
                count += 1;
                at += nlen;
            } else {
                at += 1;
            }
        }
        return Ok(Value::Int(0));
    }
    let haystack: Vec<char> = hay_str.chars().collect();
    let needle: Vec<char> = needle_str.chars().collect();
    // Map each char index to its UTF-16 code-unit offset so StartingPos and
    // returned positions match official Windows UTF-16 code-unit indexing
    // (including non-BMP surrogate pairs like emoji).
    let mut hay_u16_starts = Vec::with_capacity(haystack.len() + 1);
    let mut u16_acc = 0usize;
    for ch in &haystack {
        hay_u16_starts.push(u16_acc);
        u16_acc += ch.len_utf16();
    }
    hay_u16_starts.push(u16_acc);
    let length = u16_acc as i64;
    if offset < 0 {
        if occ_arg.is_none() {
            // A place from the right with no occurrence is the search from
            // the right.
            occurrence = -1;
        }
        // A place at the very front of a 64-bit integer would run over the
        // edge of it: the sum is taken to the edge, and the place is the
        // first character after that.
        offset = offset.saturating_add(length + 1);
    }
    if occurrence > 0 {
        offset = offset.saturating_sub(1);
    }
    if offset < 0 {
        offset = 0;
    } else if offset > length {
        offset = length;
    }
    if occurrence < 0 {
        // The search from the right, over the part of the haystack that the
        // fourth parameter leaves.
        let end_u16 = if start_given {
            offset as usize
        } else {
            u16_acc
        };
        let wanted = (-occurrence) as u64;
        let mut found = 0u64;
        if needle.len() <= haystack.len() {
            let mut at = (haystack.len() - needle.len()) as i64;
            while at >= 0 {
                let position = at as usize;
                if hay_u16_starts[position + needle.len()] <= end_u16
                    && haystack[position..position + needle.len()]
                        .iter()
                        .zip(needle.iter())
                        .all(|(left, right)| same_letter(*left, *right, sense))
                {
                    found += 1;
                    if found == wanted {
                        return Ok(Value::Int(hay_u16_starts[position] as i64 + 1));
                    }
                    if v1 {
                        at -= needle.len() as i64;
                        continue;
                    }
                }
                at -= 1;
            }
        }
        return Ok(Value::Int(0));
    }
    // The search from the left: after a match it goes on after it.
    let mut at = hay_u16_starts.partition_point(|&u| u < offset as usize);
    let mut count: i64 = 1;
    while at + needle.len() <= haystack.len() {
        if haystack[at..at + needle.len()]
            .iter()
            .zip(needle.iter())
            .all(|(left, right)| same_letter(*left, *right, sense))
        {
            if count == occurrence {
                return Ok(Value::Int(hay_u16_starts[at] as i64 + 1));
            }
            count += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    Ok(Value::Int(0))
}

/// `Ord`: the code point of the first character.
///
/// An empty text has no character, and the code point of it is zero.
pub(crate) fn ord(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(_rt, values, 0);
    Ok(Value::Int(crate::core_ops::strings::ord_first_codepoint(&text)))
}

/// The options of a `Sort`, read out of the second parameter.
pub(super) struct SortOptions {
    /// The character that ends an item: a linefeed unless `Dx` says another.
    delimiter: char,
    /// How the letters are compared.
    sense: CaseSense,
    /// `N`: each item is read as a number.
    numeric: bool,
    /// `R`: the order is reversed.
    reverse: bool,
    /// `Pn`: the compare begins this many characters into each item.
    column: usize,
    /// `Z`: the blank item after a trailing delimiter is an item of its own.
    blank_trailing: bool,
    /// `\`: the name after the last backslash is what is compared.
    naked_filename: bool,
    /// `Random`: the items are shuffled.
    random: bool,
    /// `U`: the duplicates that end up next to each other are removed.
    unique: bool,
}

/// The options of a `Sort`, read out of its second parameter.
///
/// Measured on the binary of v2.0.19, and read out of the
/// `BIF_Sort` of the source: the letters are read without the case, a letter
/// the binary does not know is ignored, and the `Random` of `R` wins over
/// the reverse order.
pub(super) fn sort_options(text: &str) -> SortOptions {
    let chars: Vec<char> = text.chars().collect();
    let mut options = SortOptions {
        delimiter: '\n',
        sense: CaseSense::Insensitive,
        numeric: false,
        reverse: false,
        column: 0,
        blank_trailing: false,
        naked_filename: false,
        random: false,
        unique: false,
    };
    let mut at = 0usize;
    while at < chars.len() {
        match chars[at].to_ascii_uppercase() {
            'C' => {
                if chars.get(at + 1).map(|c| c.to_ascii_uppercase()) == Some('L') {
                    let rest: String = chars[at + 2..].iter().take(6).collect();
                    if rest.eq_ignore_ascii_case("ogical") {
                        options.sense = CaseSense::Logical;
                        at += 8;
                    } else {
                        let rest: String = chars[at + 2..].iter().take(5).collect();
                        if rest.eq_ignore_ascii_case("ocale") {
                            at += 7;
                        } else {
                            at += 2;
                        }
                        options.sense = CaseSense::Locale;
                    }
                } else {
                    let rest: String = chars[at + 1..].iter().take(3).collect();
                    if rest.eq_ignore_ascii_case("Off") {
                        options.sense = CaseSense::Insensitive;
                        at += 4;
                    } else if chars.get(at + 1) == Some(&'0') {
                        options.sense = CaseSense::Insensitive;
                        at += 1;
                    } else {
                        let rest: String = chars[at + 1..].iter().take(2).collect();
                        if rest.eq_ignore_ascii_case("On") {
                            at += 3;
                        } else {
                            at += 1;
                        }
                        options.sense = CaseSense::Sensitive;
                    }
                }
            }
            'D' => {
                // The character after the `D` is the delimiter itself.
                if at + 1 < chars.len() {
                    options.delimiter = chars[at + 1];
                    at += 2;
                } else {
                    at += 1;
                }
            }
            'N' => {
                options.numeric = true;
                at += 1;
            }
            'P' => {
                // The number after the `P` is the column, and a number that
                // is not one starts at the first character.
                let mut next = at + 1;
                while next < chars.len() && chars[next].is_ascii_whitespace() {
                    next += 1;
                }
                let negative = next < chars.len() && chars[next] == '-';
                if negative || (next < chars.len() && chars[next] == '+') {
                    next += 1;
                }
                let mut value: i64 = 0;
                while next < chars.len() && chars[next].is_ascii_digit() {
                    value = value
                        .saturating_mul(10)
                        .saturating_add((chars[next] as u8 - b'0') as i64);
                    next += 1;
                }
                if negative {
                    value = -value;
                }
                options.column = if value < 1 { 1 } else { value as usize } - 1;
                at += 1;
            }
            'R' => {
                let rest: String = chars[at..].iter().take(6).collect();
                if rest.eq_ignore_ascii_case("Random") {
                    options.random = true;
                    at += 6;
                } else {
                    options.reverse = true;
                    at += 1;
                }
            }
            'U' => {
                options.unique = true;
                at += 1;
            }
            'Z' => {
                options.blank_trailing = true;
                at += 1;
            }
            '\\' => {
                options.naked_filename = true;
                at += 1;
            }
            _ => at += 1,
        }
    }
    options
}

/// The options of the `Sort` of the v1, read out of its second parameter.
///
/// Read in the source of v1.1.37.02 (`script2.cpp`, PerformSort): every
/// letter is one option -- the case does not matter -- and the multi-letter
/// forms of the v2 are not there: the `C` takes the case into the sort --
/// the `CL` takes the locale-insensitive mode instead -- the `D` takes the
/// next character as the delimiter, the `F` takes the name of a function
/// that stops the sort when it is not there, the `N`, `P`, `R`, `Random`,
/// `U`, `Z` and the backslash are the ones of the v2.
pub(super) fn sort_options_of_the_v1(
    rt: &Runtime<'_>,
    text: &str,
) -> (SortOptions, Option<Value>, bool) {
    let chars: Vec<char> = text.chars().collect();
    let mut options = SortOptions {
        delimiter: '\n',
        sense: CaseSense::Insensitive,
        numeric: false,
        reverse: false,
        column: 0,
        blank_trailing: false,
        naked_filename: false,
        random: false,
        unique: false,
    };
    let mut callback: Option<Value> = None;
    let mut at = 0usize;
    while at < chars.len() {
        match chars[at].to_ascii_uppercase() {
            'C' => {
                if chars.get(at + 1).map(|c| c.to_ascii_uppercase()) == Some('L') {
                    options.sense = CaseSense::Locale;
                    at += 2;
                } else {
                    options.sense = CaseSense::Sensitive;
                    at += 1;
                }
            }
            'D' => {
                if at + 1 < chars.len() {
                    options.delimiter = chars[at + 1];
                    at += 2;
                } else {
                    at += 1;
                }
            }
            'F' => {
                let mut next = at + 1;
                while next < chars.len() && (chars[next] == ' ' || chars[next] == '\t') {
                    next += 1;
                }
                let mut end = next;
                while end < chars.len() && chars[end] != ' ' && chars[end] != '\t' {
                    end += 1;
                }
                let name: String = chars[next..end].iter().collect();
                // Read in script2.cpp, PerformSort: the `F` aborts the
                // sort when the name is not a function of the script that
                // takes two or three parameters by value.
                let Some(value) = rt.the_sort_callback_of_the_v1(&name) else {
                    return (options, None, true);
                };
                callback = Some(value);
                at = end.max(at + 1);
            }
            'N' => {
                options.numeric = true;
                at += 1;
            }
            'P' => {
                let mut next = at + 1;
                while next < chars.len() && chars[next].is_ascii_whitespace() {
                    next += 1;
                }
                let negative = next < chars.len() && chars[next] == '-';
                if negative || (next < chars.len() && chars[next] == '+') {
                    next += 1;
                }
                let mut value: i64 = 0;
                while next < chars.len() && chars[next].is_ascii_digit() {
                    value = value
                        .saturating_mul(10)
                        .saturating_add((chars[next] as u8 - b'0') as i64);
                    next += 1;
                }
                if negative {
                    value = -value;
                }
                options.column = if value < 1 { 1 } else { value as usize } - 1;
                at += 1;
            }
            'R' => {
                let rest: String = chars[at..].iter().take(6).collect();
                if rest.eq_ignore_ascii_case("Random") {
                    options.random = true;
                    at += 6;
                } else {
                    options.reverse = true;
                    at += 1;
                }
            }
            'U' => {
                options.unique = true;
                at += 1;
            }
            'Z' => {
                options.blank_trailing = true;
                at += 1;
            }
            '\\' => {
                options.naked_filename = true;
                at += 1;
            }
            _ => at += 1,
        }
    }
    (options, callback, false)
}

/// The key of an item: the part of it that the options compare.
pub(super) fn sort_key(item: &str, options: &SortOptions) -> String {
    if options.column == 0 {
        return item.to_string();
    }
    item.chars().skip(options.column).collect()
}

/// The name of an item after the last backslash.
pub(super) fn naked_filename(item: &str) -> &str {
    match item.rfind('\\') {
        Some(at) => &item[at + 1..],
        None => item,
    }
}

/// `Sort`: the items of a text in order.
///
/// Measured on the binary of v2.0.19, and read out of the
/// `BIF_Sort` of the source:
///
/// - the second parameter is the options, read letter by letter: `C`, `C1`
///   and `COn` take the case into the sort, `C0`, `COff` and the default
///   leave it out, `CL`/`CLocale` look at the letters through the locale and
///   `CLogical` reads a run of digits as a number; `Dx` sets the delimiter to
///   the character after it; `N` reads each item as a number; `Pn` starts the
///   compare at the nth character; `R` reverses the order; `Random` shuffles;
///   `U` removes the adjacent duplicates; `Z` counts the blank item after a
///   trailing delimiter; `\` compares the name after the last backslash. A
///   letter the binary does not know is ignored.
/// - the third parameter is a callback, called with the two items and the
///   offset of the second from the first in the original text; the sign of
///   the number it answers orders the two, and zero leaves them in place.
/// - the first parameter is a text; an array is refused with the reason, and
///   so is a value that is not a function when the third one is given.
pub(crate) fn sort(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The variant 1 is the `Sort` of the v1: the order is the one of the
    // `qsort` of the C library of the machine (`ucrt\stdlib\qsort.cpp`), the
    // reverse order does not turn the equal items around, and the `U` writes
    // the number of the omitted duplicates into the `ErrorLevel`.
    let v1 = variant == 1;
    let contents = sort_text(rt, values, 0, line)?;
    let options_text = sort_text(rt, values, 1, line)?;
    let (options, option_callback, aborted) = if v1 {
        let (options, callback, aborted) = sort_options_of_the_v1(rt, &options_text);
        (options, callback, aborted)
    } else {
        (sort_options(&options_text), None, false)
    };
    if aborted {
        // The `F` of the v1 that names a function that is not there stops
        // the sort and leaves the variable as it is.
        if options.unique {
            rt.set_the_error_level(Value::Int(0));
        }
        return Ok(Value::Text(contents.into()));
    }
    let callback = if option_callback.is_some() {
        option_callback
    } else {
        match values.get(2) {
            None | Some(Value::Unset) => None,
            Some(value @ (Value::Object(_) | Value::List(_) | Value::Reference(_))) => {
                Some(value.clone())
            }
            Some(_) => {
                return Err(RuntimeError {
                    message: crate::runtime::invalid_parameter(3, "Sort"),
                    line,
                });
            }
        }
    };
    if contents.is_empty() {
        if v1 && options.unique {
            rt.set_the_error_level(Value::Int(0));
        }
        return Ok(Value::Text("".into()));
    }
    // A trailing delimiter is the terminator of the last item unless `Z`
    // says that the blank item after it is an item of its own.
    let mut working = contents.clone();
    let mut terminate_last = false;
    let mut trailing_crlf = false;
    if !options.blank_trailing && working.ends_with(options.delimiter) {
        terminate_last = true;
    } else if options.delimiter == '\n' {
        // The lines of a CRLF list are sorted as if the delimiter were the
        // linefeed alone, and the carriage return stays at the end of the
        // item: measured, "B`r`nA" sorts to "A`r`nB".
        let chars: Vec<char> = working.chars().collect();
        if let Some(at) = chars.iter().position(|c| *c == '\n')
            && at > 0 && chars[at - 1] == '\r' {
                trailing_crlf = true;
                terminate_last = true;
                working.push_str("\r\n");
            }
    }
    let mut items: Vec<String> = working
        .split(options.delimiter)
        .map(|item| item.to_string())
        .collect();
    if terminate_last {
        // The blank item that the last delimiter makes is not an item.
        items.pop();
    }
    if items.len() == 1 {
        if v1 && options.unique {
            rt.set_the_error_level(Value::Int(0));
        }
        return Ok(Value::Text(contents.into()));
    }
    // Where each item begins in the text being sorted: the callback is told
    // the distance between the two items it compares.
    let mut positions: Vec<usize> = Vec::with_capacity(items.len());
    let mut position = 0usize;
    for item in &items {
        positions.push(position);
        // The pointers of the items of the v1 are in TCHAR units: a text
        // of the v1 is UTF-16, and the space between two items is the
        // length of the items in UTF-16 units and one delimiter.
        position += if v1 {
            item.encode_utf16().count() + 1
        } else {
            item.chars().count() + 1
        };
    }
    let keys: Vec<String> = items.iter().map(|item| sort_key(item, &options)).collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    if v1 && let Some(callback) = &callback {
        // Read in script2.cpp, PerformSort: the callback of the `F` option
        // is the comparator of the qsort of the C library of the machine,
        // and it is handed the two items and the distance of the second
        // from the first, in UTF-16 units of the text being sorted. The
        // answer is read as a whole number, and it orders the two by its
        // sign alone.
        let is_a_function = match callback {
            Value::Object(object) => {
                let class = object.borrow().class.to_lowercase();
                class == "func" || class == "boundfunc" || class == "closure"
            }
            _ => false,
        };
        let mut failure: Option<RuntimeError> = None;
        let mut compare = |left: usize, right: usize| -> Ordering {
            if failure.is_some() {
                return Ordering::Equal;
            }
            let offset = positions[right] as i64 - positions[left] as i64;
            match call_the_sort_callback(
                rt,
                callback,
                is_a_function,
                &items[left],
                &items[right],
                offset,
                line,
            ) {
                Ok(value) => {
                    let number = token_to_int64(&value);
                    if number > 0 {
                        Ordering::Greater
                    } else if number < 0 {
                        Ordering::Less
                    } else {
                        Ordering::Equal
                    }
                }
                Err(error) => {
                    failure = Some(error);
                    Ordering::Equal
                }
            }
        };
        qsort_the_v1(&mut order, &mut compare);
        if let Some(error) = failure {
            return Err(error);
        }
    } else if let Some(callback) = &callback {
        // A function is called as a value, and any other object is asked for
        // its `Call` method: measured on the binary of v2.0.19,
        // an array as the third parameter of a `Sort` answers "This value of
        // type "Array" has no method named "Call".".
        let is_a_function = match callback {
            Value::Object(object) => {
                let class = object.borrow().class.to_lowercase();
                class == "func" || class == "boundfunc" || class == "closure"
            }
            _ => false,
        };
        let no_method = |value: &Value| RuntimeError {
            message: format!(
                "This value of type \"{}\" has no method named \"Call\".",
                value.the_kind()
            ),
            line,
        };
        // Stable bottom-up merge sort: immune to `slice::sort_by` total-order
        // panics on non-transitive AHK callbacks and propagates callback errors.
        let mut width = 1usize;
        let len = order.len();
        let mut scratch = vec![0usize; len];
        while width < len {
            let mut start = 0usize;
            while start < len {
                let mid = (start + width).min(len);
                let end = (start + width * 2).min(len);
                if mid == end {
                    scratch[start..end].copy_from_slice(&order[start..end]);
                } else {
                    let mut i = start;
                    let mut j = mid;
                    let mut k = start;
                    while i < mid && j < end {
                        let left = order[i];
                        let right = order[j];
                        let offset = positions[right] as i64 - positions[left] as i64;
                        let arguments = [
                            Value::Text(items[left].clone().into()),
                            Value::Text(items[right].clone().into()),
                            Value::Int(offset),
                        ];
                        let called = if is_a_function {
                            match crate::classes::func::call_the_value(
                                callback, &arguments, rt, line,
                            ) {
                                Some(Ok(value)) => value,
                                Some(Err(error)) => return Err(the_failure_in_one(error, line)),
                                None => return Err(no_method(callback)),
                            }
                        } else {
                            match rt.call_a_method_of_an_object(callback, "Call", &arguments, line)
                            {
                                Ok(value) => value,
                                Err(error) => return Err(the_failure_in_one(error, line)),
                            }
                        };
                        if token_to_int64(&called) > 0 {
                            scratch[k] = right;
                            j += 1;
                        } else {
                            scratch[k] = left;
                            i += 1;
                        }
                        k += 1;
                    }
                    if i < mid {
                        scratch[k..end].copy_from_slice(&order[i..mid]);
                    } else if j < end {
                        scratch[k..end].copy_from_slice(&order[j..end]);
                    }
                }
                start = end;
            }
            order.copy_from_slice(&scratch);
            width *= 2;
        }
    } else if options.random {
        if v1 {
            // Read in script2.cpp, PerformSort: every item is given one
            // `genrand_int31` number, and the qsort of the C library
            // orders the items by that number.
            let random_keys: Vec<u32> = (0..order.len())
                .map(|_| rt.next_random_int31_of_the_v1())
                .collect();
            let mut compare = |left: usize, right: usize| -> Ordering {
                let difference = random_keys[left] as i64 - random_keys[right] as i64;
                if difference > 0 {
                    Ordering::Greater
                } else if difference < 0 {
                    Ordering::Less
                } else {
                    Ordering::Equal
                }
            };
            qsort_the_v1(&mut order, &mut compare);
        } else {
            // A shuffle: the items are put in a random order, and the options
            // of `N`, `C` and `CL` are still what the duplicates are read by.
            for at in (1..order.len()).rev() {
                let pick = (rt.next_random_unit() * (at as f64 + 1.0)) as usize;
                order.swap(at, pick.min(at));
            }
        }
    } else if v1 {
        // The comparator of the v1 (`script2.cpp`, SortWithOptions): the
        // number of the item for the `N`, the text with its case for the
        // rest, and the reverse order leaves the equal items where they
        // are.
        let mut compare = |left: usize, right: usize| -> Ordering {
            let order = if options.numeric {
                let a = text_to_double(&keys[left]);
                let b = text_to_double(&keys[right]);
                let difference = a - b;
                if difference == 0.0 {
                    Ordering::Equal
                } else if difference > 0.0 {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            } else if options.naked_filename {
                compare_texts(
                    naked_filename(&items[left]),
                    naked_filename(&items[right]),
                    options.sense,
                )
            } else {
                compare_texts(&keys[left], &keys[right], options.sense)
            };
            if !options.reverse {
                order
            } else if order == Ordering::Equal {
                Ordering::Equal
            } else {
                order.reverse()
            }
        };
        qsort_the_v1(&mut order, &mut compare);
    } else if !options.naked_filename && options.numeric {
        // Precompute each item's order-preserving IEEE-754 integer key once in O(N)
        // (`bpath-rs` bijection) instead of re-parsing strings per comparison.
        let mut keyed: Vec<(u64, usize)> = order
            .iter()
            .map(|&idx| {
                let n = text_to_double(&keys[idx]);
                (
                    crate::bpath_prim::f64_to_ord64(if n.is_nan() { 0.0 } else { n }),
                    idx,
                )
            })
            .collect();
        if options.reverse {
            keyed.sort_unstable_by(|a, b| b.cmp(a));
        } else {
            keyed.sort_unstable();
        }
        for (dst, &(_, idx)) in order.iter_mut().zip(&keyed) {
            *dst = idx;
        }
    } else {
        order.sort_by(|&left, &right| {
            let order = if options.naked_filename {
                compare_texts(
                    naked_filename(&items[left]),
                    naked_filename(&items[right]),
                    options.sense,
                )
            } else {
                compare_texts(&keys[left], &keys[right], options.sense)
            };
            // A value that compares equal keeps the place it had, and the
            // reverse order turns that place around too.
            let order = if order == Ordering::Equal {
                left.cmp(&right)
            } else {
                order
            };
            if options.reverse {
                order.reverse()
            } else {
                order
            }
        });
    }
    // The duplicates that ended up next to each other are removed, and the
    // rule of a duplicate is the rule of the sort that made them adjacent.
    let mut kept: Vec<usize> = Vec::with_capacity(order.len());
    for &index in &order {
        if options.unique
            && let Some(&previous) = kept.last()
                && sort_duplicates(&items[previous], &items[index], &options) {
                    continue;
                }
        kept.push(index);
    }
    let mut out = String::with_capacity(contents.len());
    for (at, &index) in kept.iter().enumerate() {
        out.push_str(&items[index]);
        if at + 1 < kept.len() || terminate_last {
            out.push(options.delimiter);
        }
    }
    if trailing_crlf && out.ends_with("\r\n") {
        out.truncate(out.len() - 2);
    }
    if v1 && options.unique {
        rt.set_the_error_level(Value::Int((items.len() - kept.len()) as i64));
    }
    Ok(Value::Text(out.into()))
}

/// The `qsort` of the C library of the machine (UCRT), over a list of
/// places of the items.
///
/// Read in the source of the UCRT (`stdlib/qsort.cpp`): the list of eight
/// items or less is sorted by the selection of the biggest of the rest --
/// the `shortsort` -- and the bigger list is partitioned around the median
/// of the first, of the middle and of the last item, the partition of the
/// items that are equal to the pivot first, and the two parts after it.
/// The order of the items that compare equal is the order that this
/// algorithm leaves them in, and not the order that they came in.
pub(super) fn qsort_the_v1(order: &mut [usize], compare: &mut impl FnMut(usize, usize) -> Ordering) {
    const CUTOFF: isize = 8;

    fn shortsort(
        order: &mut [usize],
        lo: isize,
        hi: isize,
        compare: &mut impl FnMut(usize, usize) -> Ordering,
    ) {
        let mut hi = hi;
        while hi > lo {
            let mut max = lo;
            let mut p = lo + 1;
            while p <= hi {
                if compare(order[p as usize], order[max as usize]) == Ordering::Greater {
                    max = p;
                }
                p += 1;
            }
            order.swap(max as usize, hi as usize);
            hi -= 1;
        }
    }

    fn sort_range(
        order: &mut [usize],
        lo: isize,
        hi: isize,
        compare: &mut impl FnMut(usize, usize) -> Ordering,
    ) {
        let size = hi - lo + 1;
        if size <= CUTOFF {
            shortsort(order, lo, hi, compare);
            return;
        }
        let mut mid = lo + size / 2;
        if compare(order[lo as usize], order[mid as usize]) == Ordering::Greater {
            order.swap(lo as usize, mid as usize);
        }
        if compare(order[lo as usize], order[hi as usize]) == Ordering::Greater {
            order.swap(lo as usize, hi as usize);
        }
        if compare(order[mid as usize], order[hi as usize]) == Ordering::Greater {
            order.swap(mid as usize, hi as usize);
        }
        let mut loguy = lo;
        let mut higuy = hi;
        loop {
            if mid > loguy {
                loop {
                    loguy += 1;
                    if loguy >= mid {
                        break;
                    }
                    if compare(order[loguy as usize], order[mid as usize]) == Ordering::Greater {
                        break;
                    }
                }
            }
            if mid <= loguy {
                loop {
                    loguy += 1;
                    if loguy > hi {
                        break;
                    }
                    if compare(order[loguy as usize], order[mid as usize]) == Ordering::Greater {
                        break;
                    }
                }
            }
            loop {
                higuy -= 1;
                if higuy <= mid {
                    break;
                }
                if compare(order[higuy as usize], order[mid as usize]) != Ordering::Greater {
                    break;
                }
            }
            if higuy < loguy {
                break;
            }
            order.swap(loguy as usize, higuy as usize);
            if mid == higuy {
                mid = loguy;
            }
        }
        higuy += 1;
        if mid < higuy {
            loop {
                higuy -= 1;
                if higuy <= mid {
                    break;
                }
                if compare(order[higuy as usize], order[mid as usize]) != Ordering::Equal {
                    break;
                }
            }
        }
        if mid >= higuy {
            loop {
                higuy -= 1;
                if higuy <= lo {
                    break;
                }
                if compare(order[higuy as usize], order[mid as usize]) != Ordering::Equal {
                    break;
                }
            }
        }
        if lo < higuy {
            sort_range(order, lo, higuy, compare);
        }
        if loguy < hi {
            sort_range(order, loguy, hi, compare);
        }
    }

    let length = order.len();
    if length < 2 {
        return;
    }
    sort_range(order, 0, length as isize - 1, compare);
}

/// The text of one parameter of a `Sort`.
pub(super) fn sort_text(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    line: u32,
) -> Result<String, RuntimeError> {
    match values.get(index) {
        None => Ok(String::new()),
        // Measured on the binary of v2.0.19: the absent value is
        // no argument, and the text of no argument is the empty text.
        Some(Value::Unset) => Ok(String::new()),
        Some(value @ (Value::Object(_) | Value::List(_) | Value::Reference(_))) => {
            Err(RuntimeError {
                message: crate::runtime::requires(index + 1, "Sort", TypeName::String, value),
                line,
            })
        }
        Some(value) => Ok(rt.the_text_of(value)),
    }
}

/// Whether two items of a sort are a duplicate of each other.
///
/// The rule is the one of the binary: a numeric sort compares the numbers,
/// the logical order compares the names in that order, and the other sorts
/// compare the two items with their sense of the case.
pub(super) fn sort_duplicates(left: &str, right: &str, options: &SortOptions) -> bool {
    if options.numeric && options.column == 0 {
        text_to_double(left) == text_to_double(right)
    } else if options.sense == CaseSense::Logical {
        compare_logically(left, right) == Ordering::Equal
    } else {
        compare_texts(left, right, options.sense) == Ordering::Equal
    }
}

/// Calls the callback of the `F` option of the `Sort` of the v1, or the
/// third parameter of the `Sort` of the v2, with the two items and the
/// distance of the second from the first.
pub(super) fn call_the_sort_callback(
    rt: &mut Runtime<'_>,
    callback: &Value,
    is_a_function: bool,
    left: &str,
    right: &str,
    offset: i64,
    line: u32,
) -> Result<Value, RuntimeError> {
    let arguments = [
        Value::Text(left.to_string().into()),
        Value::Text(right.to_string().into()),
        Value::Int(offset),
    ];
    if is_a_function {
        match crate::classes::func::call_the_value(callback, &arguments, rt, line) {
            Some(Ok(value)) => Ok(value),
            Some(Err(error)) => Err(the_failure_in_one(error, line)),
            None => Err(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no method named \"Call\".",
                    callback.the_kind()
                ),
                line,
            }),
        }
    } else {
        rt.call_a_method_of_an_object(callback, "Call", &arguments, line)
            .map_err(|error| the_failure_in_one(error, line))
    }
}

/// The failure of a call, as the failure of the built-in that made it.
///
/// The details of the failure are not carried here: a built-in answers with
/// the message and the line, and the runtime names the built-in in the
/// `What`.
pub(super) fn the_failure_in_one(error: RuntimeFailure, line: u32) -> RuntimeError {
    match error {
        RuntimeFailure::Error(error)
        | RuntimeFailure::Detailed(error, _)
        | RuntimeFailure::Fatal(error) => error,
        RuntimeFailure::Thrown(value, at) => RuntimeError {
            message: value.to_text(),
            line: if at == 0 { line } else { at },
        },
        _ => RuntimeError {
            message: "the sort stopped the run.".to_string(),
            line,
        },
    }
}

/// `StrCompare`: how two texts stand to each other.
///
/// Measured on v2.0.33: `"On"` and `"Locale"` return -1, 0, or 1; `"Off"`
/// (`_wcsicmp`, ASCII-only folding) returns the difference between the first
/// mismatching UTF-16 code units (`StrCompare("ä", "Ä", "Off") == 32`).
pub(crate) fn str_compare(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let left = text_of(rt, values, 0);
    let right = text_of(rt, values, 1);
    let sense = case_sense(values, 2, "StrCompare", line)?;
    if matches!(sense, CaseSense::Insensitive) {
        let mut li = left.encode_utf16();
        let mut ri = right.encode_utf16();
        let diff = loop {
            match (li.next(), ri.next()) {
                (Some(a), Some(b)) => {
                    let a = if a < 128 { (a as u8).to_ascii_lowercase() as u16 } else { a };
                    let b = if b < 128 { (b as u8).to_ascii_lowercase() as u16 } else { b };
                    if a != b {
                        break a as i64 - b as i64;
                    }
                }
                (Some(a), None) => {
                    let a = if a < 128 { (a as u8).to_ascii_lowercase() as u16 } else { a };
                    break a as i64;
                }
                (None, Some(b)) => {
                    let b = if b < 128 { (b as u8).to_ascii_lowercase() as u16 } else { b };
                    break -(b as i64);
                }
                (None, None) => break 0,
            }
        };
        return Ok(Value::Int(diff));
    }
    let order = compare_texts(&left, &right, sense);
    Ok(Value::Int(match order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }))
}

/// `StrLen`: how many characters the text has.
pub(crate) fn str_len(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the binary of v2.0.19: the length is counted in
    // the code units of UTF-16, so `StrLen(Chr(0x1F600))` is two.
    if let Some(Value::Text(s)) = values.first() {
        let len = if s.is_ascii_fast() {
            s.len()
        } else {
            crate::text16::the_number_of_the_code_units(s)
        };
        return Ok(Value::Int(len as i64));
    }
    let text = text_of(_rt, values, 0);
    Ok(Value::Int(crate::core_ops::strings::str_len_code_units(&text)))
}

/// `StrLower` and `StrUpper`: the text in the other case.
///
/// They share one handler, and the variant says which of the two it is.
pub(crate) fn change_case(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::core_ops::strings::change_case(rt, values, line, variant)
}

/// `StrReplace`: the text with one part of it swapped for another.
///
/// v2 writes the number of the swaps into the variable of the caller, and
/// the limit says how many of them are swapped: none of them means all of
/// them. The case sense says whether the letters are taken as they are,
/// and it is off when the caller does not say.
pub(crate) fn str_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let haystack = text_argument(rt, "StrReplace", values, 0, line)?;
    let needle = text_argument(rt, "StrReplace", values, 1, line)?;
    let replacement = text_argument(rt, "StrReplace", values, 2, line)?;
    // Measured on the binary of v2.0.19: the fourth parameter of
    // the call is the sense of the case, the fifth is the variable that takes
    // the number of the swaps, and the sixth is the limit. An argument that is
    // the absent value is no argument: the case is the one of the dialect, the
    // number of the swaps is not written, and the limit is all of them.
    let sense = match values.get(3) {
        Some(Value::Unset) | None => CaseSense::Insensitive,
        Some(_) => case_sense(values, 3, "StrReplace", line)?,
    };
    // The logical order is not a sense of the case that a replacement can
    // use, and the binary refuses it here.
    if sense == CaseSense::Logical {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(4, "StrReplace"),
            line,
        });
    }
    let limit = match values.get(5) {
        Some(Value::Unset) | None => -1,
        Some(_) => number_argument(values, 5, line, "StrReplace")? as i64,
    };
    let mut replaced = 0i64;
    let out = if matches!(sense, CaseSense::Sensitive) {
        let mut out = String::with_capacity(haystack.len());
        let mut rest = haystack.as_str();
        while !needle.is_empty() && limit != 0 {
            let Some(start) = rest.find(&needle) else {
                break;
            };
            out.push_str(&rest[..start]);
            out.push_str(&replacement);
            rest = &rest[start + needle.len()..];
            replaced += 1;
            if limit > 0 && replaced >= limit {
                break;
            }
        }
        out.push_str(rest);
        out
    } else if !needle.is_empty() && limit != 0 && haystack.is_ascii() && needle.is_ascii() {
        let mut out = String::with_capacity(haystack.len());
        let hay_bytes = haystack.as_bytes();
        let needle_bytes = needle.as_bytes();
        let first_lo = needle_bytes[0].to_ascii_lowercase();
        let first_hi = needle_bytes[0].to_ascii_uppercase();
        let nlen = needle_bytes.len();
        let mut at = 0usize;
        while at + nlen <= hay_bytes.len() && (limit < 0 || replaced < limit) {
            let search_end = hay_bytes.len() - nlen;
            let Some(rel) = find_ascii_byte2(&hay_bytes[at..=search_end], first_lo, first_hi) else {
                break;
            };
            let hit = at + rel;
            if nlen == 1 || hay_bytes[hit..hit + nlen].eq_ignore_ascii_case(needle_bytes) {
                out.push_str(&haystack[at..hit]);
                out.push_str(&replacement);
                at = hit + nlen;
                replaced += 1;
            } else {
                out.push_str(&haystack[at..hit + 1]);
                at = hit + 1;
            }
        }
        out.push_str(&haystack[at..]);
        out
    } else if !needle.is_empty() && limit != 0 {
        let pin: Vec<char> = needle.chars().collect();
        let hay: Vec<(usize, char)> = haystack.char_indices().collect();
        let mut out = String::with_capacity(haystack.len());
        let mut last_byte = 0usize;
        let mut char_at = 0usize;
        while char_at + pin.len() <= hay.len() && (limit < 0 || replaced < limit) {
            let same = hay[char_at..char_at + pin.len()]
                .iter()
                .zip(pin.iter())
                .all(|((_, left), right)| same_letter(*left, *right, sense));
            if same {
                let start_byte = hay[char_at].0;
                let end_byte = hay
                    .get(char_at + pin.len())
                    .map(|(byte, _)| *byte)
                    .unwrap_or(haystack.len());
                out.push_str(&haystack[last_byte..start_byte]);
                out.push_str(&replacement);
                last_byte = end_byte;
                char_at += pin.len();
                replaced += 1;
            } else {
                char_at += 1;
            }
        }
        out.push_str(&haystack[last_byte..]);
        out
    } else {
        haystack.clone()
    };
    // The number of the swaps goes into the variable of the caller.
    if let Some(value) = values.get(4) {
        if matches!(value, Value::Unset) {
            return Ok(Value::Text(out.into()));
        }
        if !is_writable_reference(rt, value) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    5,
                    "StrReplace",
                    "a variable reference",
                    value,
                ),
                line,
            });
        }
        rt.write_reference(value, Value::Int(replaced));
    }
    Ok(Value::Text(out.into()))
}

/// The encodings the string functions of v2 name.
///
/// Measured on the binary of v2.0.19: `UTF-8`, `UTF-16` and
/// `CP0` are the names it takes, the case does not matter, and the two
/// names that are spelled without the hyphen -- `UTF8`, `UTF16` -- are not
/// names. The encoding of a call that does not name one is `UTF-16`, the
/// text of the machine.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TextEncoding {
    Utf8,
    Utf16,
    /// The code page of the machine. The tree is UTF-8 everywhere, and the
    /// code page of the box is not asked: the letters of ASCII are the
    /// same bytes in both, and the others are the ones the tree can hold.
    Cp0,
}

/// The encoding a string function was given.
pub(super) fn the_encoding_of(name: Option<&Value>) -> Result<TextEncoding, String> {
    match name {
        None => Ok(TextEncoding::Utf16),
        // The name of the encoding is read without a copy of it: a script
        // that reads a thousand texts of the same encoding does not make a
        // thousand lower case copies of it.
        Some(Value::Text(text)) => {
            if text.eq_ignore_ascii_case("utf-8") {
                Ok(TextEncoding::Utf8)
            } else if text.eq_ignore_ascii_case("utf-16") {
                Ok(TextEncoding::Utf16)
            } else if text.eq_ignore_ascii_case("cp0") {
                Ok(TextEncoding::Cp0)
            } else {
                Err("Invalid Encoding.".to_string())
            }
        }
        Some(_) => Err("Invalid Encoding.".to_string()),
    }
}

/// The bytes of a text, in an encoding.
pub(super) fn the_bytes_of(text: &str, encoding: TextEncoding) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 | TextEncoding::Cp0 => text.as_bytes().to_vec(),
        TextEncoding::Utf16 => {
            let mut bytes: Vec<u8> = Vec::with_capacity(text.len() * 2);
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
    }
}

/// The terminator of an encoding: the bytes that end a text in it.
pub(super) fn the_terminator_of(encoding: TextEncoding) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 | TextEncoding::Cp0 => vec![0],
        TextEncoding::Utf16 => vec![0, 0],
    }
}

/// The text of some bytes, in an encoding, up to a terminator or a length.
///
/// The length is the number of the units of the encoding: the bytes of
/// `UTF-8` and the sixteen-bit units of `UTF-16`. Measured on the binary of
/// v2.0.19: `StrGet(buf, 2, "UTF-8")` answers the first two
/// characters of a text of ASCII.
pub(super) fn the_text_of(
    bytes: &[u8],
    encoding: TextEncoding,
    length: Option<usize>,
    keep_nul: bool,
) -> String {
    match encoding {
        TextEncoding::Utf8 | TextEncoding::Cp0 => {
            let end = if keep_nul {
                length.map(|l| l.min(bytes.len())).unwrap_or(bytes.len())
            } else {
                let nul_end = bytes
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(bytes.len());
                length.map(|length| nul_end.min(length)).unwrap_or(nul_end)
            };
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        }
        TextEncoding::Utf16 => {
            if keep_nul {
                let max_units = length.unwrap_or(bytes.len() / 2).min(bytes.len() / 2);
                let mut units = Vec::with_capacity(max_units);
                for i in 0..max_units {
                    units.push(u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]));
                }
                return String::from_utf16_lossy(&units);
            }
            // The fast path: the units of ASCII are one byte each, and the
            // text of them goes straight into the string -- no vector of
            // units in between.
            let mut end = 0;
            let mut ascii = true;
            while end + 1 < bytes.len() {
                let unit = u16::from_le_bytes([bytes[end], bytes[end + 1]]);
                if unit == 0 {
                    break;
                }
                if unit > 0x7f {
                    ascii = false;
                    break;
                }
                end += 2;
                if let Some(length) = length
                    && end / 2 >= length {
                        break;
                    }
            }
            if ascii {
                let mut text = String::with_capacity(end / 2);
                let mut at = 0;
                while at < end {
                    text.push(bytes[at] as char);
                    at += 2;
                }
                return text;
            }
            let mut units: Vec<u16> = Vec::new();
            let mut at = 0;
            while at + 1 < bytes.len() {
                let unit = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
                if unit == 0 {
                    break;
                }
                units.push(unit);
                at += 2;
                if let Some(length) = length
                    && units.len() >= length {
                        break;
                    }
            }
            String::from_utf16_lossy(&units)
        }
    }
}

fn str_get_from_slice(
    bytes: &[u8],
    encoding: TextEncoding,
    length: Option<i64>,
    check_bounds: bool,
    line: u32,
) -> Result<Value, RuntimeError> {
    if let Some(len) = length {
        let abs_len = len.unsigned_abs() as usize;
        if check_bounds {
            let unit_bytes = if matches!(encoding, TextEncoding::Utf16) {
                2usize
            } else {
                1usize
            };
            let needed = abs_len.saturating_mul(unit_bytes);
            if needed > bytes.len() {
                return Err(RuntimeError {
                    message: "Invalid Length.".to_string(),
                    line,
                });
            }
        }
        return Ok(Value::Text(
            the_text_of(bytes, encoding, Some(abs_len), len < 0).into(),
        ));
    }
    Ok(Value::Text(the_text_of(bytes, encoding, None, false).into()))
}

/// `StrPtr`: the address of the text of a string.
///
/// Measured on the binary of v2.0.19: the parameter is a
/// text, and nothing else -- a number and an object are refused with the
/// kind they are -- and the answer is the address of the buffer of the
/// text, which is a number above zero and the same number for the same
/// variable read twice. The tree keeps the addresses of the texts that a
/// script asks for; the same text answers the same address.
pub(crate) fn str_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = match values.first() {
        Some(Value::Text(text)) => text.clone(),
        Some(value) => {
            return Err(RuntimeError {
                message: crate::runtime::expected_type(TypeName::String, value.type_name()),
                line,
            });
        }
        None => crate::runtime::Text::new(),
    };
    Ok(Value::Int(rt.the_address_of_a_text(&text)))
}

/// The bytes of the machine at an address.
///
/// The v2 reads the memory of the machine at the address: the text of a
/// string that the machine made -- the name of an installed application, the
/// path of a file -- is read out of the memory of the process. The tree
/// reads the memory of the process through the desktop, and the read is
/// safe: an address that is not readable is a reason, and not a crash of
/// the process.
///
/// Measured on the binary of v2.0.33: the `StrGet` of the address of the
/// name of an installed application answers the name, and the address is
/// one that the script never made: it is the one that the machine wrote
/// into the buffer of the script.
///
/// The bytes are read in blocks, until the terminator of the encoding is
/// found: the length of the text is not known before it is read.
pub(super) fn the_bytes_at_an_address_of_the_machine(
    rt: &mut Runtime<'_>,
    address: i64,
    encoding: TextEncoding,
) -> Option<Vec<u8>> {
    // The block that is read at a time.
    const BLOCK: i64 = 512;
    // The bound of the reading: a text of the machine is not endless, and
    // the reading of one that is does not last forever.
    const BOUND: usize = 1 << 20;
    let terminator = the_terminator_of(encoding);
    let mut bytes: Vec<u8> = Vec::new();
    while bytes.len() < BOUND {
        let size = BLOCK.min((BOUND - bytes.len()) as i64);
        let block = rt
            .desktop()
            .read_memory(address + bytes.len() as i64, size)
            .ok()?;
        if block.is_empty() {
            break;
        }
        bytes.extend_from_slice(&block);
        // The terminator can be between two blocks: the text is looked for
        // in the whole of what was read.
        if bytes
            .windows(terminator.len())
            .any(|window| window == terminator.as_slice())
        {
            break;
        }
    }
    Some(bytes)
}

/// `StrGet`: the text at an address, or the text of a buffer.
///
/// Measured on the binary of v2.0.19: the source is a buffer
/// or an address, and a text there is refused with "Parameter #1 invalid.";
/// the length and the encoding are the second and the third parameters,
/// and a second parameter that is a text is the encoding, with the length
/// left to the terminator. The encoding of a name the binary does not know
/// is refused with "Invalid Encoding.".
pub(crate) fn str_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(source) = values.first() else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "StrGet"),
            line,
        });
    };
    // The second parameter is the length when it is a number, and the
    // encoding when it is a text; the third one is the encoding. When the
    // second parameter is omitted (`StrGet(ptr,, "UTF-8")`), the third
    // parameter is still the encoding.
    let (length, encoding_name) = match values.get(1) {
        Some(value) if is_numeric_value(value) => (Some(token_to_int64(value)), values.get(2)),
        Some(Value::Unset) => (None, values.get(2)),
        Some(Value::Text(t)) if t.is_empty() => (None, values.get(2)),
        Some(value) => (None, Some(value)),
        None => (None, values.get(2)),
    };
    // A text is not a source of a `StrGet`: the v2 refuses it, whatever the
    // length is.
    //
    // Measured on the binary of v2.0.33: the `StrGet("abc", 0)` is refused
    // with "Parameter #1 invalid.", and the failure is of the class
    // `ValueError`.
    if matches!(source, Value::Text(_)) {
        return Err(RuntimeError {
            message: "Parameter #1 invalid.".to_string(),
            line,
        });
    }
    // A length of zero reads nothing: the source is not even looked at, and
    // the answer is the empty text.
    //
    // Measured on the binary of v2.0.33: the `StrGet(0, 0)` of a null
    // address is the empty text, and the `StrGet(0)` of it is refused with
    // "Parameter #1 of StrGet is invalid.".
    if length == Some(0) && matches!(source, Value::Int(_) | Value::Object(_)) {
        return Ok(Value::Text("".into()));
    }
    // Zero-copy fast path for live `Buffer` instances: borrow the backing byte
    // slice directly instead of cloning the whole buffer into a `Vec<u8>`.
    if let Some(cell) = crate::classes::buffer::live_cell(source) {
        let encoding =
            the_encoding_of(encoding_name).map_err(|message| RuntimeError { message, line })?;
        let block = cell.borrow();
        return str_get_from_slice(&block, encoding, length, true, line);
    }
    // Zero-copy path for v2.1 struct instances and nested struct views.
    if let Some((owner, offset, size)) = rt.struct_buffer_slice(source)
        && let Some(cell) = crate::classes::buffer::live_cell(&owner) {
            let encoding =
                the_encoding_of(encoding_name).map_err(|message| RuntimeError { message, line })?;
            let block = cell.borrow();
            let start = (offset.max(0) as usize).min(block.len());
            let end = start.saturating_add(size.max(0) as usize).min(block.len());
            return str_get_from_slice(&block[start..end], encoding, length, true, line);
        }
    let bytes: Vec<u8> = match source {
        // The bytes of a buffer are the bytes of the buffer.
        Value::Object(object) => {
            if object.borrow().class.eq_ignore_ascii_case("buffer") {
                crate::classes::buffer::raw_bytes(source, line).map_err(|failure| RuntimeError {
                    message: the_message_of(failure),
                    line,
                })?
            } else {
                // The v2 reads the .Ptr of the object: a plain object has
                // none, and the read is a PropertyError. An object that has
                // one gives the address to read.
                let ptr = rt.read_property(source, "Ptr", line).map_err(|failure| {
                    RuntimeError {
                        message: the_message_of(failure),
                        line,
                    }
                })?;
                match ptr {
                    Value::Int(address) => match rt.the_text_at_an_address(address) {
                        Some(text) => the_bytes_of(&text, TextEncoding::Utf16),
                        None => match crate::classes::buffer::the_buffer_at(address, line) {
                            Some((buffer, distance)) => crate::classes::buffer::raw_bytes_from(
                                &buffer,
                                distance.max(0) as usize,
                                line,
                            )
                            .map_err(|failure| RuntimeError {
                                message: the_message_of(failure),
                                line,
                            })?,
                            None => match rt.the_buffer_at(address) {
                                Some(buffer) => crate::classes::buffer::raw_bytes(&buffer, line)
                                    .map_err(|failure| RuntimeError {
                                        message: the_message_of(failure),
                                        line,
                                    })?,
                                // The text of the machine at the address: the
                                // name of a thing that the machine made.
                                None => {
                                    let encoding = the_encoding_of(encoding_name)
                                        .map_err(|message| RuntimeError { message, line })?;
                                    match the_bytes_at_an_address_of_the_machine(
                                        rt, address, encoding,
                                    ) {
                                        Some(bytes) => bytes,
                                        None => return Ok(Value::Text("".into())),
                                    }
                                }
                            },
                        },
                    },
                    _ => {
                        return Err(RuntimeError {
                            message: crate::runtime::invalid_parameter(1, "StrGet"),
                            line,
                        });
                    }
                }
            }
        }
        // The address of a text of the script: the text is a UTF-16 text,
        // and the reading of it with another encoding reads the bytes of
        // it, the way the binary reads the buffer of the variable.
        //
        // The address of a buffer is the address of the storage of it, and
        // the runtime remembers the buffer under that address: `StrPut` into
        // a buffer and `StrGet` of the address of it (including an interior
        // address such as `Buf.Ptr + offset` or a pointer returned by
        // `NtQueryObject` inside `Buf`) read the same bytes back. Measured on
        // the binary of v2.0.33.
        Value::Int(address) => match rt.the_text_at_an_address(*address) {
            Some(text) => the_bytes_of(&text, TextEncoding::Utf16),
            None => match crate::classes::buffer::the_buffer_at(*address, line) {
                Some((buffer, distance)) => crate::classes::buffer::raw_bytes_from(
                    &buffer,
                    distance.max(0) as usize,
                    line,
                )
                .map_err(|failure| RuntimeError {
                    message: the_message_of(failure),
                    line,
                })?,
                None => match rt.the_buffer_at(*address) {
                    Some(buffer) => {
                        crate::classes::buffer::raw_bytes(&buffer, line).map_err(|failure| {
                            RuntimeError {
                                message: the_message_of(failure),
                                line,
                            }
                        })?
                    }
                    None => {
                        // Measured on the binary of v2.0.33: an address in the
                        // null page of the machine (the first 64 KiB, which the
                        // system reserves) is invalid -- `StrGet(0)` and
                        // `StrGet(1)` are "Parameter #1 of StrGet is invalid."
                        if (0..0x10000).contains(address) {
                            return Err(RuntimeError {
                                message: crate::runtime::invalid_parameter(1, "StrGet"),
                                line,
                            });
                        }
                        // The text of the machine at the address: the name of a
                        // thing that the machine made. An address that names
                        // nothing at all is the empty text here; the real binary
                        // reads unmapped memory and hangs there, and the tree
                        // does not reproduce the hang.
                        let encoding = the_encoding_of(encoding_name)
                            .map_err(|message| RuntimeError { message, line })?;
                        match the_bytes_at_an_address_of_the_machine(rt, *address, encoding) {
                            Some(bytes) => bytes,
                            None => return Ok(Value::Text("".into())),
                        }
                    }
                },
            },
        },
        _ => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(1, "StrGet"),
                line,
            });
        }
    };
    let encoding =
        the_encoding_of(encoding_name).map_err(|message| RuntimeError { message, line })?;
    str_get_from_slice(&bytes, encoding, length, false, line)
}

/// `StrPut`: write a text into a buffer, or say how many bytes it needs.
///
/// Measured on the binary of v2.0.19: the parameters are the
/// text, the target, the encoding and the length; a second parameter that
/// is a text is the encoding, with the target left out -- the order of the
/// v1 -- and a target that is not a buffer is refused with "Parameter #2 of
/// StrPut is invalid.". Without a target the answer is the number of the
/// bytes the text needs, terminator included. The third parameter may be a
/// number: it is the size the caller says the target has, in characters,
/// and a text that does not fit in it is refused with "Invalid Length.".
pub(crate) fn str_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = &rt;
    let text = match values.first() {
        Some(Value::Text(text)) => text.clone(),
        Some(value @ (Value::Object(_) | Value::List(_) | Value::Reference(_))) => {
            return Err(RuntimeError {
                message: crate::runtime::requires(1, "StrPut", TypeName::String, value),
                line,
            });
        }
        Some(value) => value.to_text_in(rt).into(),
        None => crate::runtime::Text::new(),
    };
    // The parameters, in the two orders that the binary takes.
    let (target, encoding_name, length_name) = match values.get(1) {
        None => (None, values.get(2), values.get(3)),
        Some(value @ (Value::Object(_) | Value::Int(_))) => {
            if let Value::Int(address) = value
                && *address < 0x10000
            {
                return Err(RuntimeError {
                    message: crate::runtime::invalid_parameter(2, "StrPut"),
                    line,
                });
            }
            // The encoding of the write is the third parameter, and the
            // fourth when the third is empty: measured on the binary of
            // v2.0.19, `StrPut("abc", buf, "UTF-8")` and
            // `StrPut("abc", buf, , "UTF-8")` both answer 4, the bytes of
            // the UTF-8.
            let empty = values
                .get(2)
                .map(|value| value.to_text_in(rt).is_empty())
                .unwrap_or(true);
            if empty {
                (Some(value), values.get(3), None)
            } else {
                (Some(value), values.get(2), values.get(3))
            }
        }
        Some(value @ Value::Text(_)) => (None, Some(value), values.get(2)),
        Some(_) => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "StrPut"),
                line,
            });
        }
    };
    // A length with no target is not a use of v2.
    if target.is_none() && length_name.is_some() {
        return Err(RuntimeError {
            message: "Invalid parameter(s).".to_string(),
            line,
        });
    }
    // The size the caller says the target has, when the third parameter is
    // a number instead of the name of an encoding.
    let mut capacity: Option<i64> = None;
    let encoding = match encoding_name {
        Some(value) if is_numeric_value(value) => {
            capacity = Some(token_to_int64(value));
            match length_name {
                Some(enc) => {
                    the_encoding_of(Some(enc)).map_err(|message| RuntimeError { message, line })?
                }
                None => TextEncoding::Utf16,
            }
        }
        other => the_encoding_of(other).map_err(|message| RuntimeError { message, line })?,
    };
    let mut bytes = the_bytes_of(&text, encoding);
    let unit_size = match encoding {
        TextEncoding::Utf16 => 2i64,
        TextEncoding::Utf8 | TextEncoding::Cp0 => 1i64,
    };
    let units = (bytes.len() as i64) / unit_size;
    let mut terminator = true;
    let mut insufficient_buffer_error = false;
    if let Some(capacity) = capacity {
        if capacity < 0 {
            return Err(RuntimeError {
                message: "Invalid Length.".to_string(),
                line,
            });
        }
        if capacity < units {
            if matches!(encoding, TextEncoding::Utf16) {
                return Err(RuntimeError {
                    message: "Invalid Length.".to_string(),
                    line,
                });
            }
            // Measured on v2.0.33: UTF-8 / codepage `StrPut` with a length smaller
            // than the encoded text writes up to `capacity` bytes and throws
            // `OSError: (122) The data area passed to a system call is too small.`.
            bytes.truncate((capacity * unit_size) as usize);
            terminator = false;
            insufficient_buffer_error = true;
        }
        // A text that fits exactly fills the buffer it was told about, and
        // there is no room for the terminator: that is the answer of the
        // binary, which counts the bytes it wrote.
        if capacity == units {
            terminator = false;
        }
    }
    if terminator {
        bytes.extend_from_slice(&the_terminator_of(encoding));
    }
    let Some(target) = target else {
        return Ok(Value::Int(bytes.len() as i64));
    };
    let finish = |res: Result<Value, RuntimeError>| -> Result<Value, RuntimeError> {
        let ok = res?;
        if insufficient_buffer_error {
            return Err(RuntimeError {
                message: "(122) The data area passed to a system call is too small.".to_string(),
                line,
            });
        }
        Ok(ok)
    };
    let write_slice = |owner: &Value, offset: i64, capacity_bytes: i64| -> Result<Value, RuntimeError> {
        if bytes.len() as i64 > capacity_bytes {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "StrPut"),
                line,
            });
        }
        match crate::classes::buffer::write_bytes_at(owner, offset, &bytes, line) {
            Ok(_) => Ok(Value::Int(bytes.len() as i64)),
            Err(_) => Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "StrPut"),
                line,
            }),
        }
    };
    if let Value::Int(address) = *target {
        if let Some((buffer, distance)) = rt.the_buffer_at_an_address(address) {
            let size = crate::classes::buffer::size_of(&buffer, line).map_err(|_| RuntimeError {
                message: crate::runtime::invalid_parameter(2, "StrPut"),
                line,
            })?;
            return finish(write_slice(&buffer, distance as i64, size - distance as i64));
        }
        if rt.desktop().the_memory_is_written(address as u64, &bytes) {
            return finish(Ok(Value::Int(bytes.len() as i64)));
        }
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(2, "StrPut"),
            line,
        });
    }
    // A v2.1 struct instance (or nested struct view borrowing its owner's buffer).
    if let Some((owner, offset, size)) = rt.struct_buffer_slice(target) {
        return finish(write_slice(&owner, offset, size));
    }
    // The target is a buffer, and it has to hold the text.
    let size = match crate::classes::buffer::size_of(target, line) {
        Ok(size) => size,
        Err(_) => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "StrPut"),
                line,
            });
        }
    };
    finish(write_slice(target, 0, size))
}

/// The message of a failure, for a handler that has no room for the whole
/// of it.
pub(crate) fn the_message_of(failure: crate::runtime::RuntimeFailure) -> String {
    match failure {
        crate::runtime::RuntimeFailure::Error(error) => error.message,
        crate::runtime::RuntimeFailure::Detailed(error, _) => error.message,
        crate::runtime::RuntimeFailure::Thrown(value, _) => match &value {
            Value::Object(obj) => obj
                .borrow()
                .value_of("message")
                .map(|v| v.to_text())
                .unwrap_or_else(|| value.to_text()),
            _ => value.to_text(),
        },
        _ => "the runtime cannot answer that.".to_string(),
    }
}

/// `VarSetStrCapacity`: the room of the string of a variable.
///
/// Measured on the binary of v2.0.19, with the source of the
/// binary read beside the measurements:
///
/// - with a capacity the variable is emptied -- the buffer of it is made
///   again, and the text in it is the text of nothing -- and the answer is
///   the capacity of the variable, which is the one asked for when it is
///   greater than the one the variable had;
/// - with zero the text is emptied and the answer is the room that the
///   variable has, and the room of it is the one it had.
///
///   Measured on the binary of AutoHotkey v2.0.33: the
///   `VarSetStrCapacity(&x, 0)` of a script whose `x` had a room of ten
///   characters answers ten, and the room of the variable is still ten
///   after it;
/// - with nothing the variable is not touched, and the answer is the
///   capacity it has; a variable that holds a number or an object is
///   refused with the kind it holds, because a capacity is a capacity of a
///   text;
/// - with minus one the answer is the length of the text, and not the
///   capacity of it;
/// - a capacity that is negative and not minus one is an invalid
///   parameter, and so is one that can not be a number of characters.
pub(crate) fn var_set_str_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "VarSetStrCapacity"),
            line,
        });
    };
    let Value::Reference(reference) = value else {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(
                1,
                "VarSetStrCapacity",
                "a variable reference",
                value,
            ),
            line,
        });
    };
    let Some(capacity) = values.get(1) else {
        // The capacity that the variable has, and the refusal of a value
        // that is not a text at all.
        return match rt.read_reference(reference) {
            Some(Value::Text(_)) | None => Ok(Value::Int(rt.string_capacity(reference))),
            Some(other) => Err(RuntimeError {
                message: crate::runtime::expected_type(TypeName::String, other.type_name()),
                line,
            }),
        };
    };
    // The number is read the way the binary reads it: a value of any kind
    // is a number, and the text of it is parsed.
    let requested = token_to_int64(capacity);
    if requested == -1 {
        // The one capacity that answers the length of the text.
        let length = rt
            .read_reference(reference)
            .map(|value| value.to_text_in(rt).chars().count() as i64)
            .unwrap_or(0);
        return Ok(Value::Int(length));
    }
    if !(0..=i64::MAX / 2).contains(&requested) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(2, "VarSetStrCapacity"),
            line,
        });
    }
    let current = rt.string_capacity(reference);
    // The variable is emptied by the call, whether the capacity grows or
    // not: the buffer that holds it is made again.
    rt.write_reference(value, Value::Text("".into()));
    let capacity = if requested > 0 {
        rt.set_string_capacity(reference, requested.max(current));
        requested.max(current)
    } else {
        // The zero does not free the room of the variable: the answer is
        // the room that the variable has, and the room of it is the one it
        // had.
        //
        // Measured on the binary of AutoHotkey v2.0.33: the
        // `VarSetStrCapacity(&x, 0)` of a script whose `x` had a room of ten
        // characters answers ten, and the room of the variable is still ten
        // after it.
        current
    };
    Ok(Value::Int(capacity))
}

/// `SubStr`: the part of the text between two positions.
///
/// AutoHotkey counts positions from one, and a negative position counts
/// from the end: -1 is the last character.
pub(crate) fn sub_str(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the binary of v2.0.19: the text is cut in the
    // code units of UTF-16, so the second unit of a surrogate pair is a text of
    // its own -- `Ord(SubStr(Chr(0x1F600), 2))` is 0xDE00.
    let owned;
    let raw: &str = match values.first() {
        Some(Value::Text(s)) => s.as_str(),
        _ => {
            owned = text_of(_rt, values, 0);
            owned.as_str()
        }
    };
    let start = number_of(values, 1) as i64;
    let wanted_len = values
        .get(2)
        .and_then(|value| value.to_number())
        .map(|n| n as i64);
    // Zero-alloc UTF-16 fast path for ASCII strings: UTF-16 code units == bytes.
    if raw.is_ascii() {
        let len = raw.len();
        let from = start_index(start, len).min(len);
        let to = match wanted_len {
            Some(length) if length < 0 => len.saturating_sub(length.unsigned_abs() as usize).max(from),
            Some(length) => from.saturating_add(length as usize).min(len),
            None => len,
        };
        return Ok(Value::Text(raw[from..to].into()));
    }
    let text = crate::text16::the_code_units_of(raw);
    let from = start_index(start, text.len()).min(text.len());
    let sliced: Vec<u16> = match wanted_len {
        Some(length) => {
            if length < 0 {
                // A negative length leaves that many units out at the end of
                // the text.
                let to = text
                    .len()
                    .saturating_sub(length.unsigned_abs() as usize)
                    .max(from);
                text[from..to].to_vec()
            } else {
                let to = from.saturating_add(length as usize).min(text.len());
                text[from..to].to_vec()
            }
        }
        None => text[from..].to_vec(),
    };
    Ok(Value::Text((crate::text16::the_text_of(&sliced)).into()))
}

/// The place a position points at, counting from one.
///
/// A negative position counts from the end, and a position that is out of
/// the text is the end of it.
pub(super) fn start_index(start: i64, length: usize) -> usize {
    if start < 0 {
        (length as i64 + start).max(0) as usize
    } else if start == 0 {
        length
    } else {
        (start - 1) as usize
    }
}

/// `Trim`, `LTrim` and `RTrim`: the text without the characters at the end.
///
/// They share one handler, and the variant says which end: `Trim` takes
/// both of them, `LTrim` the left one and `RTrim` the right one. The
/// characters are the space and the tab, unless the caller names others.
pub(crate) fn trim(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let text_owned;
    let text: &str = match values.first() {
        Some(Value::Text(s)) => s.as_str(),
        _ => {
            text_owned = text_of(_rt, values, 0);
            text_owned.as_str()
        }
    };
    let mode = crate::core_ops::strings::TrimMode::from_variant(variant);
    let trimmed: &str = match values.get(1) {
        None | Some(Value::Unset) => crate::core_ops::strings::trim_str(text, None, mode),
        Some(arg) => {
            let omit_owned;
            let omit: &str = match arg {
                Value::Text(s) => s.as_str(),
                _ => {
                    omit_owned = arg.to_text_in(_rt);
                    omit_owned.as_str()
                }
            };
            crate::core_ops::strings::trim_str(text, Some(omit), mode)
        }
    };
    Ok(Value::Text(trimmed.into()))
}

// -- the predicates -------------------------------------------------------------

/// The `Is` functions: what the value is.
///
/// They share one handler, and the variant says which question is being
/// asked; the numbers are the ones the binary uses. The second argument
/// of the ones that take one is the mode of AutoHotkey, and the letters
/// of this tree are the Latin ones in either mode.
pub(crate) fn is_value(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = the_name_of_the_variant_of_is_value(variant);
    // The second parameter of the v2 is the kind of the value, and none
    // of the names that the binary accepts is one of them: measured on
    // the binary of v2.0.33, the
    // `IsAlnum("a", "Integer")` and the `IsAlnum("a", "Any")`
    // are refused with "Parameter #2 of IsAlnum is invalid.".
    //
    // The ones that have the second parameter are the `IsAlnum`, the
    // `IsAlpha`, the `IsLower` and the `IsUpper`, and the name of the
    // refusal is the name of them.
    if values.len() > 2 {
        return Err(RuntimeError {
            message: format!("Parameter #3 of {name} is invalid."),
            line,
        });
    }
    if let Some(mode) = values.get(1)
        && !matches!(mode, Value::Unset)
    {
        let valid_locale = (7..=10).contains(&variant)
            && matches!(mode, Value::Text(t) if t.as_str().eq_ignore_ascii_case("locale"));
        if !valid_locale {
            return Err(RuntimeError {
                message: format!("Parameter #2 of {name} is invalid."),
                line,
            });
        }
    }
    let value = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let answer = match variant {
        1 => is_number(&value),
        2 => is_integer(&value),
        3 => is_float(&value),
        4 => is_time(&value),
        5 => is_digits(&text_of_value(&value, line)?),
        6 => is_hex_digits(&text_of_value(&value, line)?),
        7 => is_alnum(&text_of_value(&value, line)?),
        8 => is_alpha(&text_of_value(&value, line)?),
        9 => is_upper(&text_of_value(&value, line)?),
        10 => is_lower(&text_of_value(&value, line)?),
        _ => is_space(&text_of_value(&value, line)?),
    };
    Ok(Value::Int(if answer { 1 } else { 0 }))
}

/// The name of the built-in of the family of the `Is`, by its number.
///
/// The name is what the refusal of the second parameter says, and it is
/// the name of the built-in of the table.
pub(super) fn the_name_of_the_variant_of_is_value(variant: u8) -> &'static str {
    match variant {
        1 => "IsNumber",
        2 => "IsInteger",
        3 => "IsFloat",
        4 => "IsTime",
        5 => "IsDigit",
        6 => "IsXDigit",
        7 => "IsAlnum",
        8 => "IsAlpha",
        9 => "IsUpper",
        10 => "IsLower",
        _ => "IsSpace",
    }
}

/// `IsObject`: whether the value is an object.
///
/// The objects of this tree are the lists and the class instances, and
/// both of them are objects the way an array is one in AutoHotkey.
pub(crate) fn is_object(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Int(0));
    let answer = crate::core_ops::runtime_ops::is_object_value(&value);
    Ok(Value::Int(if answer { 1 } else { 0 }))
}

/// `Type`: the name of the type of the value.
pub(crate) fn type_of(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first().cloned() else {
        // Measured on the binary of v2.1-alpha.39: the call with no
        // parameter answers `unset` in the v2.0 compatibility mode as well,
        // so the arity follows the dialect and not the mode of the run.
        if rt.dialect().a_type_may_be_called_without_a_parameter() {
            return Ok(Value::Text("unset".into()));
        }
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line: _line,
        });
    };
    if matches!(value, Value::Unset | Value::Skipped)
        && rt.dialect().the_absent_value_may_be_the_class_of_the_is()
    {
        return Ok(Value::Text("unset".into()));
    }
    let name = match value.type_name() {
        TypeName::Integer => "Integer",
        TypeName::Float => "Float",
        TypeName::String => "String",
        TypeName::Object => "Object",
        TypeName::VarRef => "VarRef",
        TypeName::Number => "Number",
        TypeName::Class => "Class",
        TypeName::ComValue => "ComValue",
    };
    // A class is a class: v2 names it so.
    if rt.class_name_of(&value).is_some() {
        return Ok(Value::Text("Class".into()));
    }
    // In v2+, `Type(ComObject(...))` returns the COM class/interface name
    // (e.g. `"Dictionary"` for `Scripting.Dictionary`) when available.
    if !rt.dialect().policy().runtime.com_legacy_v1_dispatch
        && let Some(object) = crate::classes::comvalue::the_object_of(&value)
        && object.pointer != 0
        && (object.kind & 0x0FFF) == 9
    {
        for kind in ["Class", "Name"] {
            if let Ok(com_name) = rt.desktop().com_type_of_the_object(&object, kind)
                && !com_name.is_empty()
            {
                return Ok(Value::Text(com_name.into()));
            }
        }
    }
    // An object is named after the class it is an instance of.
    if let Value::Object(_) = &value
        && let Some(class) = rt.class_of(&value) {
            return Ok(Value::Text(class.into()));
        }
    Ok(Value::Text(name.into()))
}

/// `IsSet`: whether the variable of the caller has a value.
///
/// Measured on the binary of v2.0.19: a variable that has no
/// value is zero and not a failure, a name that was never written is zero,
/// and an argument that is not a variable is refused with "IsSet requires a
/// variable.".
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: a built-in variable
/// is asked the way the read of it is asked -- the `A_ScriptDir` is one, the
/// `A_HotIfTimeout` of a script that sets no timeout is zero, and a name that
/// is not a built-in variable at all is zero.
///
/// Measured on the same two binaries: the argument that the dialect does not
/// take is refused when the script loads, with the reason of the dialect and
/// the text of the statement -- the parser makes that refusal, and the reason
/// of the run is the reason of the dialect for the argument that the load does
/// not see.
pub(crate) fn is_set(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match values.first() {
        // The runtime hands the argument over as a reference only when the
        // script wrote a variable: a reference of its own -- `&x` -- is a
        // value, and v2 refuses it.
        Some(Value::Reference(reference)) if reference.alias => {
            // Measured on the test suite of KeySharp (the corpus script
            // `op-null-assign.ahk`) and on the notes of v2.1-alpha: a variable
            // that holds the absent value, or the result of an access that the
            // mark of the v2.1 passed over, does not have a value, and `IsSet`
            // is zero for both of them. A built-in variable is asked the way
            // the read of it is asked.
            let set = rt.the_reference_has_a_value(reference);
            // Measured on the binaries of v2.0.33 and v2.1-alpha.39: the two
            // short names of the files are set -- outside a `Loop Files` the
            // read of them is the empty text, and in a turn of one it is the
            // short name and the short path of the file. This box refuses the
            // read of the two names, and the variable is there all the same.
            if !set && the_reference_names_a_short_name_of_a_file(rt, reference) {
                return Ok(Value::Int(1));
            }
            Ok(Value::Int(if set { 1 } else { 0 }))
        }
        // Measured on the binary of v2.0.33: the load takes a function that
        // is the argument, and the run answers one -- a function is a value
        // that is there.
        Some(value) if value.the_kind() == "Func" => Ok(Value::Int(1)),
        _ => Err(RuntimeError {
            // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the
            // reason of the v2.1 names the unset expression too. The load
            // refuses the argument that the dialect does not take; this is
            // the refusal of the argument that the load does not see -- the
            // one of a spread.
            message: if rt.dialect().the_chain_may_be_skipped() {
                "IsSet requires a variable or unset expression.".to_string()
            } else {
                "IsSet requires a variable.".to_string()
            },
            line,
        }),
    }
}

/// Whether the reference names one of the two short names of the files.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: a script can
/// neither write the two names nor declare a local of them -- the load
/// refuses the first with "This built-in variable cannot be used as an output
/// variable." and the second with "This local variable declaration conflicts
/// with an existing built-in variable." -- so a reference that names one of
/// them is the built-in variable.
pub(super) fn the_reference_names_a_short_name_of_a_file(rt: &Runtime<'_>, reference: &Reference) -> bool {
    let target = rt.the_variable_of_the_reference(reference);
    target.name.eq_ignore_ascii_case("A_LoopFileShortName")
        || target.name.eq_ignore_ascii_case("A_LoopFileShortPath")
}

/// The text of the value, when it is text.
///
/// The questions that are about the letters of a value are not about
/// numbers, and AutoHotkey says so when it is given one.
pub(super) fn text_of_value(value: &Value, line: u32) -> Result<String, RuntimeError> {
    match value {
        Value::Text(text) => Ok(text.to_string()),
        other => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::String, other.type_name()),
            line,
        }),
    }
}

/// Whether the value is a number: an integer, a float, or a text that
/// holds one.
pub(super) fn is_number(value: &Value) -> bool {
    is_integer(value) || is_float(value)
}

/// Whether the value is a whole number.
pub(super) fn is_integer(value: &Value) -> bool {
    match value {
        Value::Int(_) => true,
        Value::Float(_) => false,
        Value::Text(text) => is_integer_text(text),
        _ => false,
    }
}

/// Whether the value is a number with a point in it.
pub(super) fn is_float(value: &Value) -> bool {
    match value {
        Value::Float(_) => true,
        Value::Int(_) => false,
        Value::Text(text) => is_float_text(text),
        _ => false,
    }
}

/// Whether the text is a whole number written out.
///
/// A hexadecimal number is a whole number too, and AutoHotkey counts one
/// as an integer.
pub(super) fn is_integer_text(text: &str) -> bool {
    let text = text.trim_matches(&[' ', '\t'][..]);
    let rest = text.strip_prefix(&['+', '-'][..]).unwrap_or(text);
    if rest.is_empty() {
        return false;
    }
    if let Some(digits) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        return !digits.is_empty()
            && digits
                .chars()
                .all(|character| character.is_ascii_hexdigit());
    }
    rest.chars().all(|character| character.is_ascii_digit())
}

/// Whether the text is a number with a point in it.
pub(super) fn is_float_text(text: &str) -> bool {
    let text = text.trim_matches(&[' ', '\t'][..]);
    let rest = text.strip_prefix(&['+', '-'][..]).unwrap_or(text);
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    if let Some(exponent) = exponent {
        let exponent = exponent.strip_prefix(&['+', '-'][..]).unwrap_or(exponent);
        if exponent.is_empty() || !exponent.chars().all(|character| character.is_ascii_digit()) {
            return false;
        }
    }
    let Some(point) = mantissa.find('.') else {
        return exponent.is_some()
            && !mantissa.is_empty()
            && mantissa.chars().all(|character| character.is_ascii_digit());
    };
    let (whole, fraction) = mantissa.split_at(point);
    let fraction = &fraction[1..];
    if whole.is_empty() && fraction.is_empty() {
        return false;
    }
    whole.chars().all(|character| character.is_ascii_digit())
        && fraction.chars().all(|character| character.is_ascii_digit())
}

/// Whether the text holds nothing but the digits.
pub(super) fn is_digits(text: &str) -> bool {
    text.chars().all(|character| character.is_ascii_digit())
}

/// Whether the text holds nothing but the hexadecimal digits.
///
/// A prefix of `0x` is tolerated, the way AutoHotkey tolerates it.
pub(super) fn is_hex_digits(text: &str) -> bool {
    let rest = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    rest.chars().all(|character| character.is_ascii_hexdigit())
}

/// Whether the text holds nothing but the letters.
pub(super) fn is_alpha(text: &str) -> bool {
    text.chars()
        .all(|character| character.is_ascii_alphabetic())
}

/// Whether the text holds nothing but the letters and the digits.
pub(super) fn is_alnum(text: &str) -> bool {
    text.chars()
        .all(|character| character.is_ascii_alphanumeric())
}

/// Whether the text holds nothing but the capital letters.
pub(super) fn is_upper(text: &str) -> bool {
    text.chars().all(|character| character.is_ascii_uppercase())
}

/// Whether the text holds nothing but the small letters.
pub(super) fn is_lower(text: &str) -> bool {
    text.chars().all(|character| character.is_ascii_lowercase())
}

/// Whether the text holds nothing but the white space.
///
/// The white space of AutoHotkey is the space, the tab, the linefeed, the
/// return, the vertical tab and the formfeed.
pub(super) fn is_space(text: &str) -> bool {
    text.chars()
        .all(|character| matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'))
}

/// Whether the value is a time.
///
/// The rule is the one of AutoHotkey: the value is written as
/// `YYYYMMDDHH24MISS`, so it is a time when it holds an even number of
/// digits, from four to fourteen, and the year is one the system knows.
pub(super) fn is_time(value: &Value) -> bool {
    let text = value.to_text();
    if !text.chars().all(|character| character.is_ascii_digit()) {
        return false;
    }
    let digits = text.len();
    if !(4..=14).contains(&digits) || !digits.is_multiple_of(2) {
        return false;
    }
    let year: u32 = text[..4].parse().unwrap_or(0);
    if !(1601..=9999).contains(&year) {
        return false;
    }
    let month: u32 = if digits >= 6 { text[4..6].parse().unwrap_or(0) } else { 1 };
    if !(1..=12).contains(&month) {
        return false;
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100))
                || year.is_multiple_of(400);
            if leap { 29 } else { 28 }
        }
        _ => return false,
    };
    let day: u32 = if digits >= 8 { text[6..8].parse().unwrap_or(0) } else { 1 };
    if !(1..=max_day).contains(&day) {
        return false;
    }
    if digits >= 10 && text[8..10].parse::<u32>().unwrap_or(99) > 23 {
        return false;
    }
    if digits >= 12 && text[10..12].parse::<u32>().unwrap_or(99) > 59 {
        return false;
    }
    if digits >= 14 && text[12..14].parse::<u32>().unwrap_or(99) > 59 {
        return false;
    }
    true
}

// -- the patterns ---------------------------------------------------------------

/// `RegExMatch`: where the pattern is in the text.
///
/// The position counts from one, and it is zero when the pattern is not
/// there at all. The third parameter is the variable that the match is
/// written into, and the fourth is the place where the search begins.
///
/// Measured on the binary of v2.0.19, with the source of it
/// read beside the measurements:
///
/// - the match is an object of the class `RegExMatchInfo`, and a text that
///   does not match leaves the variable with the empty text in it -- set,
///   and not unset;
/// - the place counts from one, and a place that is zero or negative is a
///   place from the end of the text: `len + place`, and zero when that is
///   before the first character, so the place zero is the end of the text;
/// - a value that is not a variable reference is refused with "Parameter
///   #3 of RegExMatch requires a variable reference, but received a ...".
pub(super) fn utf16_pos_of_char(chars: &[char], char_idx: usize) -> usize {
    chars[..char_idx.min(chars.len())]
        .iter()
        .map(|c| c.len_utf16())
        .sum()
}

pub(super) fn char_idx_of_utf16_pos(chars: &[char], target_utf16: usize) -> usize {
    let mut acc = 0usize;
    for (idx, ch) in chars.iter().enumerate() {
        if acc >= target_utf16 {
            return idx;
        }
        acc += ch.len_utf16();
    }
    chars.len()
}

pub(crate) fn regex_match(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The output variable, when the caller gives one. An omitted parameter
    // (`RegExMatch(str, pat, , pos)`) arrives as `Unset`; in v1, any
    // non-variable expression (such as `""` or `0`) is ignored rather than
    // throwing a type error.
    let output = match values.get(2) {
        None | Some(Value::Unset) => None,
        Some(value) if is_writable_reference(rt, value) => Some(value.clone()),
        Some(_) if rt.dialect().legacy_commands() => None,
        Some(value) => {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    3,
                    "RegExMatch",
                    "a variable reference",
                    value,
                ),
                line,
            });
        }
    };
    let text = regex_text(rt, values, 0, "RegExMatch", line)?;
    let pattern = regex_text(rt, values, 1, "RegExMatch", line)?;
    // The place where the search begins, the way `BIF_RegEx` reads it.
    let chars: Vec<char> = text.chars().collect();
    let utf16_len = chars.iter().map(|c| c.len_utf16()).sum::<usize>() as i64;
    let mut starting = 0usize;
    if let Some(value) = values.get(3)
        && !matches!(value, Value::Unset)
    {
        if !is_numeric_value(value) {
            if !rt.dialect().legacy_commands() {
                return Err(RuntimeError {
                    message: crate::runtime::requires(4, "RegExMatch", TypeName::Number, value),
                    line,
                });
            }
        } else {
            let raw = token_to_int64(value) as i32 as i64;
            let place = if rt.dialect().legacy_commands() {
                // Measured on v1.1.37.02: `starting_offset = ParamIndexToInt(...) - 1`,
                // and a place below zero counts from the end of the text (`-1` begins
                // at `b` and `0` begins at `c` on `"abc"`).
                let mut place = raw - 1;
                if place < 0 {
                    place += utf16_len;
                    if place < 0 {
                        place = 0;
                    }
                } else if place > utf16_len {
                    place = utf16_len;
                }
                place
            } else {
                // Measured on v2.0.34: `StartingPos <= 0` counts from the end (`0` is
                // past the end, `-1` is the last char `c` on `"abc"`), while `>= 1` is
                // 1-based (`1` is `a`, `4` is past the end).
                let mut place = raw;
                if place <= 0 {
                    place += utf16_len;
                    if place < 0 {
                        place = 0;
                    }
                } else if place > utf16_len {
                    place = utf16_len;
                } else {
                    place -= 1;
                }
                place
            };
            starting = char_idx_of_utf16_pos(&chars, place as usize);
        }
    }
    if rt.the_v2_1_mode_is_carried()
        && let Some(output) = &output
    {
        rt.unset_reference(output);
    }
    let regex = match rt.the_regex_of(&pattern) {
        Ok(regex) => regex,
        Err(message) => {
            if rt.dialect().legacy_commands() {
                // Measured on v1.1.37.02: a pattern that does not compile is
                // not a failure of the script. Outside a `try` the ErrorLevel
                // holds the message and the function answers the empty text;
                // the output variable is not touched. Inside a `try` the
                // failure throws, with the name of the built-in for `What`.
                if rt.in_a_try_block() {
                    return Err(RuntimeError { message, line });
                }
                rt.set_the_error_level(Value::Text(message.into()));
                return Ok(Value::Text("".into()));
            }
            return Err(RuntimeError { message, line });
        }
    };
    let mut scratch = crate::regex::MatchScratch::new();
    let found = regex_find_with_callouts(
        rt,
        &regex,
        &text,
        &chars,
        &pattern,
        starting,
        false,
        &mut scratch,
        line,
    )?;
    let legacy = rt.dialect().legacy_commands();
    let Some(found) = found else {
        if legacy {
            rt.set_the_error_level(Value::Int(0));
            if let Some(output) = &output {
                if regex.options().object_mode {
                    rt.write_reference(output, Value::Text("".into()));
                } else if regex.options().position_mode {
                    rt.write_reference(output, Value::Int(0));
                    the_v1_subpattern_positions(rt, &regex, output, None, &chars);
                } else {
                    rt.write_reference(output, Value::Text("".into()));
                    the_v1_subpattern_texts(rt, &regex, output, None, &chars);
                }
            }
            return Ok(Value::Int(0));
        }
        // The text that does not match leaves the variable with the empty
        // text in v2.0 / compat, or `unset` in strict v2.1.
        if !rt.the_v2_1_mode_is_carried()
            && let Some(output) = &output
        {
            rt.write_reference(output, Value::Text("".into()));
        }
        return Ok(Value::Int(0));
    };
    let place = utf16_pos_of_char(&chars, found.span().0) as i64 + 1;
    if legacy {
        rt.set_the_error_level(Value::Int(0));
    }
    if let Some(output) = &output {
        if legacy {
            if regex.options().object_mode {
                // Measured on the binary of v1.1.37.02: the `O)` mode of the v1
                // writes an object of its own, which counts the code units of
                // the text and answers a blank text where the object of v2
                // refuses the read.
                rt.write_reference(
                    output,
                    crate::classes::regexmatchinfo::of_the_v1(&text, &regex, &found),
                );
            } else if regex.options().position_mode {
                let (start, end) = found.span();
                let length = utf16_pos_of_char(&chars, end) as i64
                    - utf16_pos_of_char(&chars, start) as i64;
                rt.write_reference(output, Value::Int(length));
                the_v1_subpattern_positions(rt, &regex, output, Some(&found), &chars);
            } else {
                rt.write_reference(output, Value::Text(found.text(&chars).into()));
                the_v1_subpattern_texts(rt, &regex, output, Some(&found), &chars);
            }
        } else {
            rt.write_reference(
                output,
                crate::classes::regexmatchinfo::of(&text, &regex, &found),
            );
        }
    }
    Ok(Value::Int(place))
}

/// The subpattern variables of a `RegExMatch` of the v1 in the default mode.
///
/// Read in `RegExSetSubpatternVars` of `source/script2.cpp`: a group that
/// carries a name is written under the name alone, and the variable of its
/// number is not touched; a group without a name is written under the number.
/// A name that two groups share (`J)`) is written once and the match of the
/// first of them that took part wins. When the text did not match, every
/// variable is written blank.
pub(super) fn the_v1_subpattern_texts(
    rt: &mut Runtime<'_>,
    regex: &crate::regex::Regex,
    output: &Value,
    found: Option<&crate::regex::Match>,
    chars: &[char],
) {
    let dupnames = regex.options().dupnames;
    let mut matched_named: Vec<String> = Vec::new();
    for group in 1..regex.group_count() {
        if let Some(name) = regex.name_of(group) {
            let key = name.to_ascii_lowercase();
            if found.is_some() && dupnames && matched_named.contains(&key) {
                continue;
            }
            let text = found
                .and_then(|found| found.group(group, chars))
                .unwrap_or_default();
            rt.write_reference_suffix(output, name, Value::Text(text.into()));
            if dupnames && found.is_some_and(|found| found.span_of(group).is_some()) {
                matched_named.push(key);
            }
        } else {
            let text = found
                .and_then(|found| found.group(group, chars))
                .unwrap_or_default();
            rt.write_reference_suffix(output, &group.to_string(), Value::Text(text.into()));
        }
    }
}

/// The subpattern variables of a `RegExMatch` of the v1 in the `P)` mode.
///
/// Read in `RegExSetSubpatternVars`: every group writes `Pos<name>` and
/// `Len<name>` under its name, or `Pos<n>` and `Len<n>` under its number when
/// it has no name; the places and the lengths are the code units of the text
/// and a group that took no part is at the place zero with the length zero.
pub(super) fn the_v1_subpattern_positions(
    rt: &mut Runtime<'_>,
    regex: &crate::regex::Regex,
    output: &Value,
    found: Option<&crate::regex::Match>,
    chars: &[char],
) {
    let dupnames = regex.options().dupnames;
    let mut matched_named: Vec<String> = Vec::new();
    let the_span = |group: usize| -> (i64, i64) {
        match found.and_then(|found| found.span_of(group)) {
            Some((start, end)) => {
                let start16 = utf16_pos_of_char(chars, start) as i64;
                let end16 = utf16_pos_of_char(chars, end) as i64;
                (start16 + 1, end16 - start16)
            }
            None => (0, 0),
        }
    };
    for group in 1..regex.group_count() {
        let (place, length) = the_span(group);
        if let Some(name) = regex.name_of(group) {
            let key = name.to_ascii_lowercase();
            if found.is_some() && dupnames && matched_named.contains(&key) {
                continue;
            }
            rt.write_reference_suffix(output, &format!("Pos{name}"), Value::Int(place));
            rt.write_reference_suffix(output, &format!("Len{name}"), Value::Int(length));
            if dupnames && found.is_some_and(|found| found.span_of(group).is_some()) {
                matched_named.push(key);
            }
        } else {
            rt.write_reference_suffix(output, &format!("Pos{group}"), Value::Int(place));
            rt.write_reference_suffix(output, &format!("Len{group}"), Value::Int(length));
        }
    }
}

/// The text of one pattern parameter of a `RegExMatch` or a `RegExReplace`.
///
/// Measured on the binary of v2.0.19: an object is refused
/// with the kind it got, and a value that is not an object is written as
/// its text.
pub(super) fn regex_text(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    match values.get(index) {
        None => Ok(String::new()),
        Some(Value::Unset) => Ok(String::new()),
        Some(value @ (Value::Object(_) | Value::List(_) | Value::Reference(_))) => {
            Err(RuntimeError {
                message: crate::runtime::requires(index + 1, name, TypeName::String, value),
                line,
            })
        }
        Some(value) => Ok(rt.the_text_of(value)),
    }
}

/// `RegExReplace`: the text with the matches of the pattern replaced.
///
/// The replacement may name the groups of the pattern with `$1` or `\1`.
/// v2 writes the number of the swaps into the variable of the caller, and
/// the case of the letters is the one of the options of the pattern: the
/// pattern begins with `(?i)` when the case is not to be looked at.
///
/// The replacement of the v1 and of the v2 ends at the first null, the way
/// a zero-terminated text does. The v2.1 keeps the whole text (alpha.10).
pub(crate) fn regex_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    regex_replace_with(rt, values, line, None)
}

/// `RegExReplace` of the v2.1: a callback may stand in the place of the
/// replacement text.
///
/// Measured on the documentation of v2.1-alpha (`RegExReplace.htm`) and on
/// `source/lib/regex.cpp`: the callback takes one parameter, the match
/// object of the `RegExMatchInfo` class, and what it answers becomes the
/// replacement of that match. The other parameters keep the meaning they
/// have in the v2, and a third parameter that is not callable is still the
/// text of the replacement.
pub(crate) fn v21_regex_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on AutoHotkey v2.1-alpha.40: any object passed as parameter #3
    // is invoked as a replacement callback (`Func`, functor `Object`, or
    // `MethodError` if it has no `Call` method).
    let callback = values.get(2).filter(|value| matches!(value, Value::Object(_)));
    match callback {
        Some(callback) => regex_replace_with(rt, values, line, Some(callback)),
        None => regex_replace_with(rt, values, line, None),
    }
}

/// Whether the value is called as a function value.
///
/// A function, a closure and a bound function are called as values. Any
/// other object is asked for its `Call` method, the way the v2 answers for
/// an object that is not a functor.
pub(super) fn is_a_function_value(value: &Value) -> bool {
    let Value::Object(object) = value else {
        return false;
    };
    let class = object.borrow().class.to_lowercase();
    class == "func" || class == "boundfunc" || class == "closure"
}

/// The answer of the callback of one match of a v2.1 `RegExReplace`.
pub(super) fn the_replacement_of_the_callback(
    rt: &mut Runtime<'_>,
    callback: &Value,
    text: &str,
    regex: &crate::regex::Regex,
    found: &crate::regex::Match,
    line: u32,
) -> Result<String, RuntimeError> {
    let matched = crate::classes::regexmatchinfo::of(text, regex, found);
    let arguments = [matched];
    let answer = if is_a_function_value(callback) {
        match crate::classes::func::call_the_value(callback, &arguments, rt, line) {
            Some(answer) => answer,
            None => Err(crate::runtime::RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "This value of type \"{}\" has no method named \"Call\".",
                    callback.type_name().name()
                ),
                line,
            })),
        }
    } else {
        rt.call_a_method_of_an_object(callback, "Call", &arguments, line)
    };
    match answer {
        Ok(value) => Ok(value.to_text_in(rt)),
        Err(failure) => Err(the_failure_in_one(failure, line)),
    }
}

/// Validate callout targets (v2 requires every referenced callout to exist) and
/// run a regex search, invoking script callouts when the pattern contains any.
#[allow(clippy::too_many_arguments)]
pub(crate) fn regex_find_with_callouts(
    rt: &mut Runtime<'_>,
    regex: &crate::regex::Regex,
    text: &str,
    chars: &[char],
    pattern: &str,
    starting: usize,
    non_empty_at: bool,
    scratch: &mut crate::regex::MatchScratch,
    line: u32,
) -> Result<Option<crate::regex::Match>, RuntimeError> {
    if !regex.has_callouts() {
        let res = if non_empty_at {
            regex.find_at_chars_non_empty_at(chars, starting, scratch)
        } else {
            regex.find_at_chars_scratch(chars, starting, scratch)
        };
        return res.map_err(|reason| RuntimeError {
            message: reason,
            line,
        });
    }
    let legacy = rt.dialect().legacy_commands();
    if !legacy {
        for spec in regex.callouts() {
            let target_name = spec.name.as_deref().unwrap_or("pcre_callout");
            if rt.resolve_callout_target(target_name).is_none() {
                let extra = match &spec.name {
                    Some(name) => name.clone(),
                    None if spec.number == 255 => "pcre_callout".to_string(),
                    None => format!("C{}", spec.number),
                };
                rt.set_callout_extra(extra);
                return Err(RuntimeError {
                    message: "Invalid callout".to_string(),
                    line,
                });
            }
        }
    }
    let mut callout_err: Option<RuntimeError> = None;
    let mut handler = |partial: &crate::regex::Match,
                       number: u8,
                       name: Option<&str>,
                       start_pos: usize|
     -> Result<crate::regex::CalloutAction, String> {
        let target_name = name.unwrap_or("pcre_callout");
        let Some(callable) = rt.resolve_callout_target(target_name) else {
            // In v1, missing `pcre_callout` is silently ignored.
            return Ok(crate::regex::CalloutAction::Continue);
        };
        let match_arg = if legacy {
            if regex.options().object_mode {
                crate::classes::regexmatchinfo::of_the_v1(text, regex, partial)
            } else {
                Value::Text(partial.text(chars).into())
            }
        } else {
            crate::classes::regexmatchinfo::of(text, regex, partial)
        };
        let found_pos = utf16_pos_of_char(chars, start_pos) as i64 + 1;
        let arguments = [
            match_arg,
            Value::Int(number as i64),
            Value::Int(found_pos),
            Value::Text(text.into()),
            Value::Text(pattern.into()),
        ];
        let answer = if is_a_function_value(&callable) {
            match crate::classes::func::call_the_value(&callable, &arguments, rt, line) {
                Some(answer) => answer,
                None => Err(crate::runtime::RuntimeFailure::Error(RuntimeError {
                    message: "Invalid callout".to_string(),
                    line,
                })),
            }
        } else {
            rt.call_a_method_of_an_object(&callable, "Call", &arguments, line)
        };
        match answer {
            Ok(val) => {
                let code = match val {
                    Value::Int(n) => n,
                    Value::Float(f) => f as i64,
                    Value::Text(ref s) if s.is_empty() => 0,
                    Value::Unset => 0,
                    other => token_to_int64(&other),
                };
                if code > 0 {
                    Ok(crate::regex::CalloutAction::Fail)
                } else if code < 0 {
                    Ok(crate::regex::CalloutAction::Abort)
                } else {
                    Ok(crate::regex::CalloutAction::Continue)
                }
            }
            Err(failure) => {
                callout_err = Some(the_failure_in_one(failure, line));
                Ok(crate::regex::CalloutAction::Abort)
            }
        }
    };
    let res = if non_empty_at {
        regex.find_at_chars_non_empty_at_with_callout(chars, starting, scratch, Some(&mut handler))
    } else {
        regex.find_at_chars_scratch_with_callout(chars, starting, scratch, Some(&mut handler))
    };
    if let Some(err) = callout_err {
        return Err(err);
    }
    res.map_err(|reason| RuntimeError {
        message: reason,
        line,
    })
}

/// The body of `RegExReplace`, with the callback of the v2.1 when there is
/// one.
pub(super) fn regex_replace_with(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    callback: Option<&Value>,
) -> Result<Value, RuntimeError> {
    let text = regex_text(rt, values, 0, "RegExReplace", line)?;
    let pattern = regex_text(rt, values, 1, "RegExReplace", line)?;
    let replacement = if callback.is_some() {
        // A callback takes the place of the text; the text is not read.
        String::new()
    } else if !rt.dialect().legacy_commands()
        && let Some(value @ Value::Object(_)) = values.get(2)
    {
        // Measured on AutoHotkey v2.0.33: RegExReplace rejects non-string
        // objects (including Func, Array, and Object) as parameter #3.
        return Err(RuntimeError {
            message: crate::runtime::requires(3, "RegExReplace", TypeName::String, value),
            line,
        });
    } else {
        text_argument(rt, "RegExReplace", values, 2, line)?
    };
    // The v1 and the v2 pass the replacement to the regex library as a
    // zero-terminated text, so a null inside it ends the replacement there.
    // Measured on the notes of v2.1-alpha.10: the v2.1 passes the length
    // too, and keeps the tail after the first null.
    let replacement = if rt.dialect().the_struct_keyword_is_known() {
        replacement
    } else {
        match replacement.find('\0') {
            Some(at) => replacement[..at].to_string(),
            None => replacement,
        }
    };
    let limit = match values.get(4) {
        None | Some(Value::Unset) => -1,
        Some(value) => {
            if !is_numeric_value(value) && !rt.dialect().legacy_commands() {
                return Err(RuntimeError {
                    message: crate::runtime::requires(5, "RegExReplace", TypeName::Number, value),
                    line,
                });
            }
            number_of(values, 4) as i64
        }
    };
    let characters: Vec<char> = text.chars().collect();
    let utf16_len = characters.iter().map(|c| c.len_utf16()).sum::<usize>() as i64;
    let starting = match values.get(5) {
        None | Some(Value::Unset) => 0usize,
        Some(value) => {
            if !is_numeric_value(value) && !rt.dialect().legacy_commands() {
                return Err(RuntimeError {
                    message: crate::runtime::requires(6, "RegExReplace", TypeName::Number, value),
                    line,
                });
            }
            let raw = token_to_int64(value) as i32 as i64;
            let place = if rt.dialect().legacy_commands() {
                let mut place = raw - 1;
                if place < 0 {
                    place += utf16_len;
                    if place < 0 {
                        place = 0;
                    }
                } else if place > utf16_len {
                    place = utf16_len;
                }
                place
            } else {
                let mut place = raw;
                if place <= 0 {
                    place += utf16_len;
                    if place < 0 {
                        place = 0;
                    }
                } else if place > utf16_len {
                    place = utf16_len;
                } else {
                    place -= 1;
                }
                place
            };
            char_idx_of_utf16_pos(&characters, place as usize)
        }
    };
    let legacy = rt.dialect().legacy_commands();
    let regex = match rt.the_regex_of(&pattern) {
        Ok(regex) => regex,
        Err(message) => {
            if legacy {
                // Measured on v1.1.37.02: the pattern that does not compile
                // writes its message in the ErrorLevel outside a `try` and
                // answers the empty text; the variable of the count is not
                // touched. Inside a `try` the failure throws.
                if rt.in_a_try_block() {
                    return Err(RuntimeError { message, line });
                }
                rt.set_the_error_level(Value::Text(message.into()));
                return Ok(Value::Text("".into()));
            }
            return Err(RuntimeError { message, line });
        }
    };
    let plain_replacement = callback.is_none()
        && if legacy {
            !replacement.contains('$')
        } else {
            !replacement.contains(['$', '\\'])
        };
    let mut out = String::with_capacity(text.len());
    let mut at = starting.min(characters.len());
    out.extend(characters[..at].iter());
    let mut copied = at;
    let mut replaced = 0i64;
    let mut limit = limit;
    let mut empty_retry = false;
    let mut scratch = crate::regex::MatchScratch::new();
    loop {
        if limit == 0 {
            break;
        }
        let found = if empty_retry {
            // The official binary (`RegExReplace` of `source/script2.cpp`)
            // asks again at the same place for a match of at least one
            // character, with `PCRE_NOTEMPTY | PCRE_ANCHORED`. When none is
            // there, the character is copied and the search goes on.
            let found = regex_find_with_callouts(
                rt,
                &regex,
                &text,
                &characters,
                &pattern,
                at,
                true,
                &mut scratch,
                line,
            )?;
            match found {
                Some(found) => found,
                None => {
                    if at < characters.len() {
                        out.push(characters[at]);
                        at += 1;
                        copied = at;
                    } else {
                        break;
                    }
                    empty_retry = false;
                    continue;
                }
            }
        } else {
            let found = regex_find_with_callouts(
                rt,
                &regex,
                &text,
                &characters,
                &pattern,
                at,
                false,
                &mut scratch,
                line,
            )?;
            match found {
                Some(found) => found,
                None => break,
            }
        };
        let (start, end) = found.span();
        out.extend(characters[copied..start].iter());
        if plain_replacement {
            out.push_str(&replacement);
        } else if let Some(callback) = callback {
            let expansion =
                the_replacement_of_the_callback(rt, callback, &text, &regex, &found, line)?;
            out.push_str(&expansion);
        } else if legacy {
            let expansion = expand_replacement_of_the_v1(&replacement, &regex, &found, &characters);
            out.push_str(&expansion);
        } else {
            let expansion = expand_replacement(&replacement, &regex, &found, &characters);
            out.push_str(&expansion);
        }
        replaced += 1;
        limit = limit.saturating_sub(1);
        copied = end;
        at = end;
        empty_retry = start == end;
    }
    out.extend(characters[copied.min(characters.len())..].iter());
    if legacy {
        rt.set_the_error_level(Value::Int(0));
    }
    // The number of the swaps goes into the variable of the caller. An omitted
    // count parameter (`RegExReplace(s, p, r, , limit)`) arrives as `Unset`,
    // and in v1 any non-variable expression is ignored.
    if let Some(value) = values.get(3) {
        match value {
            Value::Unset => {}
            _ if is_writable_reference(rt, value) => rt.write_reference(value, Value::Int(replaced)),
            _ if rt.dialect().legacy_commands() => {}
            _ => {
                return Err(RuntimeError {
                    message: crate::runtime::wants_a_reference(
                        4,
                        "RegExReplace",
                        "a variable reference",
                        value,
                    ),
                    line,
                });
            }
        }
    }
    Ok(Value::Text(out.into()))
}

/// Put the groups of the match into the replacement.
pub(super) fn apply_replacement_case(text: String, case_mod: Option<char>) -> String {
    match case_mod {
        Some('U' | 'u') => crate::core_ops::strings::to_upper_1to1(&text),
        Some('L' | 'l') => crate::core_ops::strings::to_lower_1to1(&text),
        Some('T' | 't') => title_case(&text),
        _ => text,
    }
}

///
/// A group is named with `$1` or `\1`, and `$$` is a dollar of its own.
/// AutoHotkey's `$U` / `$L` / `$T` case-conversion modifiers transform the
/// referenced group (`$U1`, `$L{name}`, `$T0`, etc.).
pub(super) fn expand_replacement(
    replacement: &str,
    regex: &crate::regex::Regex,
    found: &crate::regex::Match,
    characters: &[char],
) -> String {
    let mut out = String::new();
    let mut rest = replacement;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        if let Some(after_dollar) = tail.strip_prefix('$') {
            out.push('$');
            rest = after_dollar;
            continue;
        }
        let (case_mod, ref_tail) = match tail.chars().next() {
            Some(ch @ ('U' | 'u' | 'L' | 'l' | 'T' | 't')) => {
                let after_mod = &tail[1..];
                if after_mod.starts_with('{')
                    || after_mod.chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    (Some(ch), after_mod)
                } else {
                    (None, tail)
                }
            }
            _ => (None, tail),
        };
        // The group may be named in braces (`${10}`, `$U{name}`) or as a single
        // unbraced digit (`$0`–`$9`); unbraced `$10` is group 1 followed by `"0"`.
        let (braced_ok, name, after) = match ref_tail.strip_prefix('{') {
            Some(braced) => match braced.find('}') {
                Some(close) => (true, &braced[..close], &braced[close + 1..]),
                None => (false, "", ref_tail),
            },
            None => {
                if ref_tail.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                    (false, &ref_tail[..1], &ref_tail[1..])
                } else {
                    (false, "", ref_tail)
                }
            }
        };
        match name.parse::<usize>() {
            Ok(group) => {
                let text = found.group(group, characters).unwrap_or_default();
                out.push_str(&apply_replacement_case(text, case_mod));
                rest = after;
            }
            // A group that is named: `${year}` or `$U{year}`. Measured on the
            // binary of v2.0.19/v2.0.34: when a case modifier is present and a
            // braced name is not a group, it expands to empty text.
            Err(_) => match regex.group_number(name) {
                Some(group) => {
                    let text = found.group(group, characters).unwrap_or_default();
                    out.push_str(&apply_replacement_case(text, case_mod));
                    rest = after;
                }
                None if case_mod.is_some() && braced_ok => {
                    rest = after;
                }
                None => {
                    out.push('$');
                    rest = tail;
                }
            },
        }
    }
    out.push_str(rest);
    out
}

/// The number of a name between the braces of the replacement of the v1.
///
/// Read in `RegExReplace` of `source/script2.cpp`: a name that is a pure
/// number -- with the sign, the float and the hex that `IsPureNumeric` of
/// the v1 takes -- is cut to a whole number by `_ttoi`, which reads the
/// digits before the point or the letter of the exponent and drops the rest.
/// The text that is not a number answers `None`, and the caller looks for a
/// group of that name.
pub(super) fn the_v1_number_of_a_braced_name(name: &str) -> Option<i64> {
    if !crate::core_ops::parsing::is_pure_numeric(name) {
        return None;
    }
    let bytes = name.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    let mut negative = false;
    if at < bytes.len() && (bytes[at] == b'-' || bytes[at] == b'+') {
        negative = bytes[at] == b'-';
        at += 1;
    }
    let mut value: i32 = 0;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        value = value
            .wrapping_mul(10)
            .wrapping_add((bytes[at] - b'0') as i32);
        at += 1;
    }
    Some(if negative { -(value as i64) } else { value as i64 })
}

/// The replacement of a `RegExReplace` of the v1.
///
/// Read in `RegExReplace` of `source/script2.cpp`: the only marker is the
/// `$`. A `$` may be followed by a transform (`U`, `L`, `T`) and then by a
/// single digit (`$15` is the group one and the literal `5`), a number or a
/// name between braces (`${1}`, `${name}`), another `$` (one literal `$`),
/// or anything else (the `$` stays literal). A backreference that names no
/// group, or a group that took no part, is the empty text. The backslash is
/// a literal character: the v1 has no `\1`.
pub(super) fn expand_replacement_of_the_v1(
    replacement: &str,
    regex: &crate::regex::Regex,
    found: &crate::regex::Match,
    characters: &[char],
) -> String {
    let source: Vec<char> = replacement.chars().collect();
    let mut out = String::new();
    let mut at = 0usize;
    while at < source.len() {
        if source[at] != '$' {
            out.push(source[at]);
            at += 1;
            continue;
        }
        let mut transform: Option<char> = None;
        let mut extra_offset = 0usize;
        let mut char_after = source.get(at + 1).copied();
        if let Some(character) = char_after {
            let upper = character.to_ascii_uppercase();
            if matches!(upper, 'U' | 'L' | 'T') {
                transform = Some(upper);
                extra_offset = 1;
                char_after = source.get(at + 2).copied();
            }
        }
        // `None` is the `INT_MIN` of the source: the text has no
        // backreference under the dollar. `Some(n)` with a negative `n` is a
        // backreference to a group that is not there, which expands to the
        // empty text.
        let mut reference: Option<i64> = None;
        // The place the source's `src` points at when the dollar is read. It
        // moves over a brace and over a digit, and the loop resumes after it.
        let mut src = at;
        match char_after {
            Some('{') => {
                let name_start = at + 2 + extra_offset;
                if let Some(relative) = source
                    .get(name_start..)
                    .and_then(|tail| tail.iter().position(|&character| character == '}'))
                {
                    let close = name_start + relative;
                    let length = close - name_start;
                    if length > 0 {
                        if length < 33 {
                            let name: String = source[name_start..close].iter().collect();
                            reference = Some(
                                match the_v1_number_of_a_braced_name(&name) {
                                    Some(number) => number,
                                    None => {
                                        let mut matched = -1i64;
                                        for group in 1..regex.group_count() {
                                            if regex.name_of(group).is_some_and(|candidate| {
                                                candidate.eq_ignore_ascii_case(&name)
                                            }) && found.span_of(group).is_some()
                                            {
                                                matched = group as i64;
                                                break;
                                            }
                                        }
                                        matched
                                    }
                                },
                            );
                        }
                        // A name that is too long is not a backreference for
                        // the source: it resumes at the brace and copies it.
                        src = close;
                    }
                }
            }
            Some('$') => {
                // `++src` moves to the next character, which is copied in
                // the place of the whole `$...`: `$$` is one `$` and `$U$`
                // is `U$`.
                src = at + 1;
            }
            Some(digit) if digit.is_ascii_digit() => {
                reference = Some((digit as u8 - b'0') as i64);
                src = at + 1 + extra_offset;
            }
            _ => {}
        }
        if let Some(number) = reference {
            let text = if number >= 0 && (number as usize) < regex.group_count() {
                found
                    .group(number as usize, characters)
                    .unwrap_or_default()
            } else {
                String::new()
            };
            out.push_str(&apply_replacement_case(text, transform));
            at = src + 1;
            continue;
        }
        if src != at {
            out.push(source[src]);
            at = src + 1;
            continue;
        }
        out.push(source[at]);
        at += 1;
    }
    out
}

