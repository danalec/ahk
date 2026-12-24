//! The date of the v1.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02 and read in the source
//! of it (`util.cpp`, `YYYYMMDDToSystemTime`): the date is the number of
//! the year, the month, the day, the hour, the minute and the second --
//! the `YYYYMMDDHH24MISS` -- and each group is read in a fixed slice of
//! the UTF-16 text: the first four characters for the year, and two
//! characters each for the month, the day, the hour, the minute and the
//! second.
//!
//! Each slice is read the way `_ttoi` reads it: leading whitespace and a
//! sign are read, and the first character that is not a digit ends the
//! number. The text is not trimmed: a space in front of the year makes the
//! year 0, which is not a date, and a space inside a slice is skipped by
//! `_ttoi` while the slices after it keep their places -- the
//! "20200101 120000" is the hour 1 of the minute 20, and the
//! "20200101x120000" is the minute 20.
//!
//! A group that is not there is not read: the "20200101" is the first of
//! January of 2020, and the "202001011" is the first of January of 2020 at
//! one in the morning. The date that is not one is refused: the year is
//! before 1601, the month is not one of the twelve, the day is not one
//! that the month has, the hour is above 23, and the minute and the second
//! are above 59. The text that is not a number is not a date either.

use alloc::vec::Vec;

use crate::core_ops::date::{DateTime, day_of_week, day_of_year, days_in_month};

/// The date of the v1 that the text holds.
///
/// The text that is not a date is not one, and the answer of the caller is
/// then zero or the empty text.
pub(crate) fn the_date_of_the_v1(text: &str) -> Option<DateTime> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.is_empty() {
        return None;
    }
    let length = units.len();
    let year = the_integer_of_the_slice(&units, 0, 4);
    let month = if length > 4 {
        the_integer_of_the_slice(&units, 4, 2)
    } else {
        1
    };
    let day = if length > 6 {
        the_integer_of_the_slice(&units, 6, 2)
    } else {
        1
    };
    let hour = if length > 8 {
        the_integer_of_the_slice(&units, 8, 2)
    } else {
        0
    };
    let minute = if length > 10 {
        the_integer_of_the_slice(&units, 10, 2)
    } else {
        0
    };
    let second = if length > 12 {
        the_integer_of_the_slice(&units, 12, 2)
    } else {
        0
    };
    if !(1601..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
        return None;
    }
    Some(DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millisecond: 0,
        weekday: day_of_week(year, month, day),
        yday: day_of_year(year, month, day),
    })
}

/// The number that a slice of the text holds, the way `_ttoi` reads it.
///
/// The slice is at most the count of the characters asked for; the
/// whitespace in front of the sign is skipped, the sign is read, and the
/// digits that follow it are the number. A slice that holds no digit is
/// zero.
fn the_integer_of_the_slice(units: &[u16], at: usize, count: usize) -> i64 {
    if at >= units.len() {
        return 0;
    }
    let end = (at + count).min(units.len());
    let slice = &units[at..end];
    let mut index = 0usize;
    while index < slice.len() && is_whitespace_of_the_v1(slice[index]) {
        index += 1;
    }
    let mut negative = false;
    if index < slice.len() && (slice[index] == u16::from(b'+') || slice[index] == u16::from(b'-'))
    {
        negative = slice[index] == u16::from(b'-');
        index += 1;
    }
    let mut number = 0i64;
    let mut digits = 0usize;
    while index < slice.len() {
        let unit = slice[index];
        if !(u16::from(b'0')..=u16::from(b'9')).contains(&unit) {
            break;
        }
        number = number * 10 + i64::from(unit - u16::from(b'0'));
        digits += 1;
        index += 1;
    }
    if digits == 0 {
        0
    } else if negative {
        -number
    } else {
        number
    }
}

/// Whether the character is the whitespace that `_ttoi` skips.
fn is_whitespace_of_the_v1(unit: u16) -> bool {
    matches!(unit, 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20)
}
