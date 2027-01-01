//! The form in which the tables are stored: numbers in LEB128, seven bits in a byte.

use alloc::vec::Vec;

/// Reads the numbers of a table.
pub struct Numbers<'a>(pub &'a [u8]);

impl Numbers<'_> {
    pub fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    pub fn number(&mut self) -> Option<u32> {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = self.byte()?;
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
            shift += 7;
        }
    }
}

/// Ranges of characters, sorted, each with a small value.
pub struct Ranges(Vec<(u32, u32, u8)>);

impl Ranges {
    pub fn unpack(packed: &[u8]) -> Self {
        let mut numbers = Numbers(packed);
        let mut ranges = Vec::new();
        let mut at = 0;
        while let (Some(gap), Some(length), Some(value)) =
            (numbers.number(), numbers.number(), numbers.byte())
        {
            let from = at + gap;
            at = from + length;
            ranges.push((from, at, value));
        }
        Self(ranges)
    }

    /// The value of the range that has the character, or 0.
    pub fn value(&self, character: char) -> u8 {
        let code = u32::from(character);
        let after = self.0.partition_point(|range| range.0 <= code);
        match after.checked_sub(1).map(|index| self.0[index]) {
            Some((_, to, value)) if code <= to => value,
            _ => 0,
        }
    }
}
