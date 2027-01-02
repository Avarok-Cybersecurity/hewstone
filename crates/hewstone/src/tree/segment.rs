//! The names and keys of steps.

use super::{Segment, Step};
use crate::{convert, json::push_escaped};
use alloc::{format, string::String, vec::Vec};

/// How many digits a number in a segment has at most.
const DIGITS: usize = 10;

/// The segment of a step as the inside of a JSON string. Words have none.
pub fn segment(text: &str, step: &Step) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    match step.segment {
        Segment::Name((from, to)) => push_escaped(&mut out, &text.as_bytes()[from..to]),
        Segment::Number((from, to)) => out = short_number(&text[from..to]).into_bytes(),
        Segment::Text((from, to)) => out = key(&text[from..to]),
        Segment::Nothing => return None,
    }
    Some(out)
}

/// All steps in one text, as the inside of a JSON string. What comes first has no dot and no brackets.
pub fn accessor(text: &str, steps: &[Step]) -> Vec<u8> {
    let mut out = Vec::new();
    for step in steps {
        let found = segment(text, step).unwrap_or_default();
        let (before, after) = match step.segment {
            _ if out.is_empty() => ("", ""),
            Segment::Name(_) => (".", ""),
            _ => ("[", "]"),
        };
        for part in [before.as_bytes(), &found, after.as_bytes()] {
            out.extend_from_slice(part);
        }
    }
    out
}

/// The value of a string or a heredoc between quotes, which JSON shows as `\"`.
fn key(source: &str) -> Vec<u8> {
    let mut json = Vec::new();
    // It was read before, so it has a value, and that is one string: `{"a":"..."}`.
    let _ = convert::convert(&format!("a={source}\n"), &mut json);
    let json = String::from_utf8_lossy(&json);
    let value = json.strip_prefix("{\"a\":\"").and_then(|rest| rest.strip_suffix("\"}"));
    let value = value.unwrap_or_default().replace("$${", "${").replace("%%{", "%{");
    format!("\\\"{value}\\\"").into_bytes()
}

/// A number with at most ten digits, as `%.10g` of C writes it.
fn short_number(literal: &str) -> String {
    let (digits, exponent) = literal.split_once(['e', 'E']).unwrap_or((literal, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all: Vec<u8> = whole.bytes().chain(fraction.bytes()).collect();
    let zeros = all.iter().take_while(|digit| **digit == b'0').count();
    let mut kept: Vec<u8> = all[zeros..].to_vec();
    // Of the first digit: how many places it stands before the point.
    let mut power = exponent.parse::<i64>().unwrap_or(0) + whole.len() as i64 - zeros as i64 - 1;
    if kept.len() > DIGITS {
        let rest = kept.split_off(DIGITS);
        let half = rest[0].cmp(&b'5').then(if rest[1..].iter().any(|digit| *digit != b'0') {
            core::cmp::Ordering::Greater
        } else {
            core::cmp::Ordering::Equal
        });
        let odd = kept[DIGITS - 1] % 2 == 1;
        if half.is_gt() || (half.is_eq() && odd) {
            while kept.last() == Some(&b'9') {
                kept.pop();
            }
            match kept.last_mut() {
                Some(digit) => *digit += 1,
                None => {
                    kept.push(b'1');
                    power += 1;
                }
            }
        }
    }
    let end = kept.iter().rposition(|digit| *digit != b'0').map_or(0, |last| last + 1);
    kept.truncate(end);
    let kept: String = kept.into_iter().map(char::from).collect();
    if kept.is_empty() {
        return "0".into();
    }
    let (first, rest) = kept.split_at(1);
    if power < -4 || power >= DIGITS as i64 {
        let point = if rest.is_empty() { "" } else { "." };
        let sign = if power < 0 { '-' } else { '+' };
        return format!("{first}{point}{rest}e{sign}{:02}", power.unsigned_abs());
    }
    if power < 0 {
        return format!("0.{}{kept}", "0".repeat(power.unsigned_abs() as usize - 1));
    }
    let before = power as usize + 1;
    match kept.split_at_checked(before) {
        Some((whole, rest)) if !rest.is_empty() => format!("{whole}.{rest}"),
        _ => format!("{kept:0<before$}"),
    }
}
