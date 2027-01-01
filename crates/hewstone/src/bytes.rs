//! What each byte can be, as one table, so that the loops over text look at a byte only once.

/// May begin or continue a name. Bytes beyond ASCII need a closer look.
pub const NAME: u8 = 1;
/// May only continue a name.
pub const INSIDE_NAME: u8 = 2;
/// Something else than text in a string, or the sign that may begin it.
pub const STRING: u8 = 4;
/// The same for a heredoc.
pub const HEREDOC: u8 = 8;
/// Needs an escape in JSON.
pub const ESCAPED: u8 = 16;
/// From here on a character may need another normal form: the first bytes of U+0300 and later.
pub const COMPOSED: u8 = 32;

static KINDS: [u8; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        table[byte] = match byte as u8 {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => NAME,
            b'0'..=b'9' | b'-' => INSIDE_NAME,
            b'"' | b'\\' => STRING | ESCAPED,
            b'\n' | b'\r' => STRING | HEREDOC | ESCAPED,
            b'$' | b'%' => STRING | HEREDOC,
            0..=0x1f => ESCAPED,
            0xcc..=0xff => COMPOSED,
            _ => 0,
        };
        byte += 1;
    }
    table
};

pub fn is(byte: u8, kinds: u8) -> bool {
    KINDS[usize::from(byte)] & kinds != 0
}

/// The first place from `at` on with a byte of these kinds, or the end.
#[inline]
pub fn find(text: &[u8], at: usize, kinds: u8) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    rest.iter().position(|byte| is(*byte, kinds)).map_or(text.len(), |found| at + found)
}

/// The first place from `at` on with a byte of none of these kinds, or the end.
#[inline]
pub fn skip(text: &[u8], at: usize, kinds: u8) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    rest.iter().position(|byte| !is(*byte, kinds)).map_or(text.len(), |found| at + found)
}

const ONES: u64 = u64::from_ne_bytes([1; 8]);
const HIGHS: u64 = ONES << 7;

/// Not zero if one of eight bytes is this one.
fn has(word: u64, byte: u8) -> u64 {
    let other = word ^ (ONES * byte as u64);
    other.wrapping_sub(ONES) & !other & HIGHS
}

/// Skips groups of eight bytes as long as none of them is meant by `stop`.
#[inline]
fn skip_words(text: &[u8], mut at: usize, stop: impl Fn(u64) -> u64) -> usize {
    while let Some(bytes) = text.get(at..).and_then(<[u8]>::first_chunk) {
        if stop(u64::from_ne_bytes(*bytes)) != 0 {
            break;
        }
        at += 8;
    }
    at
}

/// The place of the next line feed, or the end.
pub fn find_line_feed(text: &[u8], at: usize) -> usize {
    let at = skip_words(text, at, |word| has(word, b'\n'));
    let rest = text.get(at..).unwrap_or_default();
    rest.iter().position(|byte| *byte == b'\n').map_or(text.len(), |found| at + found)
}

/// The next byte that needs an escape in JSON, or the end.
pub fn find_escaped(text: &[u8], at: usize) -> usize {
    let control = |word: u64| word.wrapping_sub(ONES * 0x20) & !word & HIGHS;
    let at = skip_words(text, at, |word| has(word, b'"') | has(word, b'\\') | control(word));
    find(text, at, ESCAPED)
}

/// The first place from `at` on without a space.
pub fn skip_spaces(text: &[u8], at: usize) -> usize {
    let at = skip_words(text, at, |word| word ^ (ONES * b' ' as u64));
    let rest = text.get(at..).unwrap_or_default();
    rest.iter().position(|byte| *byte != b' ').map_or(text.len(), |found| at + found)
}
