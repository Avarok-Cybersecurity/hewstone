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
    /// The nearest number of 64 bits.
    exponent: i64,
    /// Whether the exponent has more than 64 bits.
    too_long: bool,
}

fn parts(literal: &str) -> Parts<'_> {
    let (digits, exponent) = literal.split_once(['e', 'E']).unwrap_or((literal, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let value = exponent.parse();
    Parts {
        whole: whole.trim_start_matches('0'),
        fraction: fraction.trim_end_matches('0'),
        too_long: value.is_err(),
        exponent: value.unwrap_or(if exponent.starts_with('-') { i64::MIN } else { i64::MAX }),
    }
}

fn digits(source: &[u8]) -> usize {
    source.iter().take_while(|byte| byte.is_ascii_digit()).count()
}

/// The length of the exponent at the start of some bytes, or 0.
pub fn exponent(source: &[u8]) -> usize {
    let before = match source {
        [b'e' | b'E', b'+' | b'-', ..] => 2,
        [b'e' | b'E', ..] => 1,
        _ => return 0,
    };
    match digits(&source[before..]) {
        0 => 0,
        count => before + count,
    }
}

/// The length of the number literal at the start of some bytes.
pub fn length(source: &[u8]) -> usize {
    let mut end = digits(source);
    if source.get(end) == Some(&b'.') {
        let fraction = digits(&source[end + 1..]);
        if fraction > 0 || exponent(&source[end + 1..]) > 0 {
            end += 1 + fraction;
        }
    }
    end + exponent(&source[end..])
}

/// The same for what was meant as a number but is none: `1.2.3`, `1..2`, `1e5e5`.
pub fn wrong_length(source: &[u8]) -> usize {
    let mut end = length(source);
    loop {
        let rest = &source[end..];
        let dots = rest.iter().take_while(|byte| **byte == b'.').count();
        match (length(&rest[dots..]), exponent(rest)) {
            (0, 0) => return end,
            (0, more) => end += more,
            // Without dots the digits would have been part of the number.
            (more, _) => end += dots + more,
        }
    }
}

/// Whether the number is too large or too small to be accepted at all: about 2 to the power of 2 to the power
/// of 31, and the same below 1.
pub fn is_out_of_range(literal: &str) -> bool {
    let Parts { whole, fraction, exponent, too_long } = parts(literal);
    if too_long {
        return true;
    }
    let digits = || whole.bytes().chain(fraction.bytes());
    // Nobody writes 38 digits before such an exponent; then an estimate is good enough.
    let bits = if digits().count() <= 38 {
        let value = digits().fold(0u128, |value, digit| value * 10 + u128::from(digit - b'0'));
        i64::from(128 - value.leading_zeros())
    } else {
        digits().count() as i64 * 10 / 3
    };
    let size = exponent.saturating_sub(fraction.len() as i64).saturating_add(bits);
    bits > 0 && i32::try_from(size).is_err()
}

/// A number with this many digits before the point counts as infinite.
const INFINITE: i64 = 646_456_994;

impl Converter<'_> {
    /// Takes the number literal that begins here.
    pub(super) fn number(&mut self) -> Step<Span> {
        let from = self.at;
        self.at += length(&self.source[from..]);
        // `1.2.3` is one wrong number, and not an element of 1.2.
        let more = wrong_length(&self.source[from..]) > self.at - from;
        if more || is_out_of_range(&self.text[from..self.at]) {
            return Err(Stop::Invalid);
        }
        Ok((from, self.at))
    }

    /// Writes a literal as JSON: the same digits, without what JSON does not allow.
    pub(super) fn write_number(&mut self, (from, to): Span) {
        if to - from > 9 {
            self.check_finite(from, to);
        }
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

    /// A value may be larger than a JavaScript number, but not as large as the language allows.
    fn check_finite(&mut self, from: usize, to: usize) {
        let Parts { whole, fraction, exponent, .. } = parts(&self.text[from..to]);
        let is_zero = whole.is_empty() && fraction.is_empty();
        let leading = if whole.is_empty() {
            fraction.bytes().take_while(|digit| *digit == b'0').count()
        } else {
            0
        };
        let before = (whole.len() as i64 - leading as i64).saturating_add(exponent);
        if before >= INFINITE && !is_zero {
            self.infinite = true;
        }
    }

    /// Writes a literal as it stands in texts and keys: all digits and no exponent.
    pub(super) fn push_plain_number(&mut self, (from, to): Span) -> Step<()> {
        let Parts { whole, fraction, exponent, .. } = parts(&self.text[from..to]);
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
        if before >= INFINITE {
            self.raw.push_str("+Inf");
            return Ok(());
        }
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
