//! Dialect-neutral version string comparison (`VerCompare`).

use alloc::vec::Vec;
use core::cmp::Ordering;

/// Compare two version strings, supporting optional comparison operators
/// (`<`, `<=`, `>`, `>=`, `=`) on the second argument.
pub fn ver_compare(first: &str, second: &str) -> i64 {
    if let Some((operator, wanted)) = split_operator(second) {
        let order = compare_versions(first, wanted.trim());
        let answer = match operator {
            "<" => order < 0,
            "<=" => order <= 0,
            ">" => order > 0,
            ">=" => order >= 0,
            _ => order == 0,
        };
        return answer as i64;
    }
    compare_versions(first, second.trim()) as i64
}

fn split_operator(version: &str) -> Option<(&'static str, &str)> {
    let trimmed = version.trim_start();
    for operator in ["<=", ">=", "<", ">", "="] {
        if let Some(rest) = trimmed.strip_prefix(operator) {
            return Some((operator, rest));
        }
    }
    None
}

/// The order of two version strings.
///
/// Components above 2147483647 clamp to 2147483647 (matching AHK's `#Requires`/`VerCompare`).
pub fn compare_versions(first: &str, second: &str) -> i32 {
    let (first_numbers, first_pre) = split_version(first);
    let (second_numbers, second_pre) = split_version(second);
    let order = compare_numbers(&first_numbers, &second_numbers);
    if order != 0 {
        return order;
    }
    match (first_pre, second_pre) {
        (None, None) => 0,
        (Some(_), None) => -1,
        (None, Some(_)) => 1,
        (Some(first_pre), Some(second_pre)) => compare_pre(first_pre, second_pre),
    }
}

fn split_version(version: &str) -> (Vec<u64>, Option<&str>) {
    let trimmed = version.trim();
    let (numbers, pre) = match trimmed.split_once('-') {
        Some((numbers, pre)) => (numbers, Some(pre)),
        None => (trimmed, None),
    };
    let numbers = numbers
        .split('.')
        .map(|part| part.trim().parse::<u64>().unwrap_or(0).min(2147483647))
        .collect();
    (numbers, pre)
}

fn compare_numbers(first: &[u64], second: &[u64]) -> i32 {
    let count = first.len().max(second.len());
    for index in 0..count {
        let left = first.get(index).copied().unwrap_or(0);
        let right = second.get(index).copied().unwrap_or(0);
        if left != right {
            return if left < right { -1 } else { 1 };
        }
    }
    0
}

fn compare_pre(first: &str, second: &str) -> i32 {
    let mut left_parts = first.split('.');
    let mut right_parts = second.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return 0,
            (None, Some(_)) => return -1,
            (Some(_), None) => return 1,
            (Some(l), Some(r)) => {
                let order = match (l.parse::<u64>(), r.parse::<u64>()) {
                    (Ok(ln), Ok(rn)) => ln.cmp(&rn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => l.cmp(r),
                };
                if order != Ordering::Equal {
                    return match order {
                        Ordering::Less => -1,
                        Ordering::Equal => 0,
                        Ordering::Greater => 1,
                    };
                }
            }
        }
    }
}
