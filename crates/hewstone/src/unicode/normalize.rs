//! Normalization Form C (UAX #15).

use super::packed::{Numbers, Ranges};
use alloc::{string::String, vec::Vec};

/// Text in which every character is below this one is in the normal form already.
pub const FIRST_AFFECTED: char = '\u{300}';

// Hangul syllables are computed.
const SYLLABLES: u32 = 0xac00;
const LEADING: u32 = 0x1100;
const VOWELS: u32 = 0x1161;
const TRAILING: u32 = 0x11a7;

/// The tables, unpacked.
pub struct Normalizer {
    order: Ranges,
    /// Character, first part, second part or 0. Sorted by character.
    parts: Vec<(u32, u32, u32)>,
    /// First part, second part, character. Sorted.
    pairs: Vec<(u32, u32, u32)>,
}

impl Normalizer {
    pub fn new() -> Self {
        let mut numbers = Numbers(include_bytes!("parts.bin"));
        let (mut parts, mut pairs) = (Vec::new(), Vec::new());
        let mut code = 0;
        while let (Some(gap), Some(kind), Some(first)) =
            (numbers.number(), numbers.byte(), numbers.number())
        {
            code += gap;
            let second = if kind == 0 { 0 } else { numbers.number().unwrap_or(0) };
            parts.push((code, first, second));
            if kind == 2 {
                pairs.push((first, second, code));
            }
        }
        pairs.sort_unstable();
        Self { order: Ranges::unpack(include_bytes!("order.bin")), parts, pairs }
    }

    pub fn push(&self, text: &str, out: &mut String) {
        // Each character with its rank, taken apart, and the marks of one letter in the order of their ranks.
        let mut all: Vec<(char, u8)> = Vec::with_capacity(text.len());
        text.chars().for_each(|character| self.take_apart(character, &mut all));
        let mut at = 0;
        while at < all.len() {
            let marks = all[at..].iter().take_while(|(_, rank)| *rank != 0).count();
            all[at..at + marks].sort_by_key(|(_, rank)| *rank);
            at += marks.max(1);
        }
        self.put_together(&all, out);
    }

    fn take_apart(&self, character: char, all: &mut Vec<(char, u8)>) {
        let code = u32::from(character);
        if (SYLLABLES..SYLLABLES + 11172).contains(&code) {
            let index = code - SYLLABLES;
            let trailing = index % 28;
            let letters = [LEADING + index / 588, VOWELS + index % 588 / 28, TRAILING + trailing];
            let count = if trailing == 0 { 2 } else { 3 };
            all.extend(
                letters[..count].iter().filter_map(|code| Some((char::from_u32(*code)?, 0))),
            );
            return;
        }
        match self.parts.binary_search_by_key(&code, |entry| entry.0) {
            Ok(index) => {
                let (_, first, second) = self.parts[index];
                // The first part can have parts of its own, at most three levels; the second has none.
                char::from_u32(first).into_iter().for_each(|part| self.take_apart(part, all));
                if second != 0 {
                    all.extend(char::from_u32(second).map(|part| (part, self.order.value(part))));
                }
            }
            Err(_) => all.push((character, self.order.value(character))),
        }
    }

    fn put_together(&self, all: &[(char, u8)], out: &mut String) {
        let mut at = 0;
        while at < all.len() {
            let (mut letter, rank) = all[at];
            at += 1;
            if rank != 0 {
                out.push(letter);
                continue;
            }
            // The marks that stay, and the rank of the last of them: one blocks those that follow.
            let begin = out.len();
            let mut blocked = 0;
            let mut stayed = false;
            while let Some((mark, rank)) = all.get(at).copied() {
                let reachable = if stayed { blocked < rank && blocked != 0 } else { true };
                match self.composed(letter, mark).filter(|_| reachable) {
                    Some(whole) => letter = whole,
                    None if rank == 0 => break,
                    None => {
                        out.push(mark);
                        stayed = true;
                        blocked = rank;
                    }
                }
                at += 1;
            }
            out.insert(begin, letter);
        }
    }

    fn composed(&self, first: char, second: char) -> Option<char> {
        let (a, b) = (u32::from(first), u32::from(second));
        if (LEADING..LEADING + 19).contains(&a) && (VOWELS..VOWELS + 21).contains(&b) {
            return char::from_u32(SYLLABLES + ((a - LEADING) * 21 + (b - VOWELS)) * 28);
        }
        let syllable = (SYLLABLES..SYLLABLES + 11172).contains(&a) && (a - SYLLABLES) % 28 == 0;
        if syllable && (TRAILING + 1..TRAILING + 28).contains(&b) {
            return char::from_u32(a + b - TRAILING);
        }
        let index = self.pairs.binary_search_by_key(&(a, b), |pair| (pair.0, pair.1)).ok()?;
        char::from_u32(self.pairs[index].2)
    }
}
