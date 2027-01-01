//! Numbers.

use super::{Converter, Span, Step, Stop};
use alloc::string::String;
use core::iter::repeat_n;

/// A number in a key or a text is written out in full. This many digits are allowed, which is far more
/// than a number of this language can hold exactly.
const MAX_WRITTEN: i64 = 4096;

/// The parts of a literal: digits before and after the point, exponent.
struct Parts<'a> {
    whole: &'a str,
    fraction: &'a str,
    exponent: i64,
}

fn parts(literal: &str) -> Parts<'_> {
    let (digits, exponent) = literal.split_once(['e', 'E']).unwrap_or((literal, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    Parts {
        whole: whole.trim_start_matches('0'),
        fraction: fraction.trim_end_matches('0'),
        exponent: exponent.parse().unwrap_or(if exponent.starts_with('-') { i64::MIN } else { i64::MAX }),
    }
}

/// The length of the number literal at the start of some bytes.
pub fn length(source: &[u8]) -> usize {
    let digits = |from: usize| source[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let exponent = |from: usize| {
        let sign = usize::from(matches!(source.get(from + 1), Some(b'+' | b'-')));
        let found = matches!(source.get(from), Some(b'e' | b'E')) && from + 1 + sign < source.len();
        let count = if found { digits(from + 1 + sign) } else { 0 };
        if count == 0 { 0 } else { 1 + sign + count }
    };
    let mut end = digits(0);
    if source.get(end) == Some(&b'.') {
        let fraction = digits(end + 1);
        if fraction > 0 || exponent(end + 1) > 0 {
            end += 1 + fraction;
        }
    }
    end + exponent(end)
}

/// Whether the exponent is so large that the literal is not accepted.
pub fn is_out_of_range(literal: &str) -> bool {
    let exponent = parts(literal).exponent;
    exponent >= i64::from(i32::MAX) || exponent <= i64::MIN + 1
}

impl Converter<'_> {
    /// Takes the number literal that begins here.
    pub(super) fn number(&mut self) -> Step<Span> {
        let from = self.at;
        self.at += length(&self.source[from..]);
        // `1.2.3` is one wrong number, and not an element of 1.2.
        let more = self.peek() == b'.' && self.byte(self.at + 1).is_ascii_digit();
        if more || is_out_of_range(&self.text[from..self.at]) {
            return Err(Stop::Invalid);
        }
        Ok((from, self.at))
    }

    /// Writes a literal as JSON: the same digits, without what JSON does not allow.
    pub(super) fn write_number(&mut self, (from, to): Span) {
        let literal = &self.source[from..to];
        let zeros = literal.iter().take_while(|byte| **byte == b'0').count();
        let whole = literal[zeros..].first().is_some_and(u8::is_ascii_digit);
        let literal = &literal[if whole { zeros } else { zeros - 1 }..];
        match literal.windows(2).position(|pair| pair[0] == b'.' && !pair[1].is_ascii_digit()) {
            Some(point) => {
                self.out.extend_from_slice(&literal[..point]);
                self.out.extend_from_slice(&literal[point + 1..]);
            }
            None => self.out.extend_from_slice(literal),
        }
    }

    /// Writes a literal as it stands in texts and keys: all digits and no exponent.
    pub(super) fn push_plain_number(&mut self, (from, to): Span) -> Step<()> {
        let Parts { whole, fraction, exponent } = parts(&self.text[from..to]);
        // The digits, and how many of them stand before the point.
        let digits = whole.chars().chain(fraction.chars());
        let leading = digits.clone().take_while(|digit| *digit == '0').count();
        let mut significant: String = digits.skip(leading).collect();
        significant.truncate(significant.trim_end_matches('0').len());
        if significant.is_empty() {
            self.raw.push('0');
            return Ok(());
        }
        let before = (whole.len() as i64 - leading as i64).saturating_add(exponent);
        if before.saturating_abs() > MAX_WRITTEN {
            return Err(Stop::LongNumber(from));
        }
        let count = significant.len();
        if before <= 0 {
            self.raw.push_str("0.");
            self.raw.extend(repeat_n('0', before.unsigned_abs() as usize));
            self.raw.push_str(&significant);
        } else if before as usize >= count {
            self.raw.push_str(&significant);
            self.raw.extend(repeat_n('0', before as usize - count));
        } else {
            self.raw.push_str(&significant[..before as usize]);
            self.raw.push('.');
            self.raw.push_str(&significant[before as usize..]);
        }
        Ok(())
    }
}
