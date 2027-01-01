//! From HCL straight to JSON text, in one pass and without a tree.
//!
//! Nearly everything in HCL becomes either a piece of JSON structure or a copy of the source between `${` and
//! `}`, so each construct writes its JSON as it is read. Where a later character changes what an earlier
//! one meant (`[1, 2]` is an array, `[1, 2][0]` is text) the output is cut back to a mark.
//!
//! This pass only knows valid input. At anything else it stops with [`Stop::Invalid`], and `diagnose` reads
//! the text again to say what is wrong.

mod assemble;
mod body;
mod collection;
mod expression;
pub mod heredoc;
pub mod number;
pub mod quoted;
mod template;
mod term;

use crate::bytes::{find_line_feed, is, skip, skip_spaces, INSIDE_NAME, NAME};
use crate::{
    failure::{Failure, Kind},
    unicode::Unicode,
    MAX_DEPTH,
};
use alloc::{string::String, vec::Vec};
use assemble::Item;

/// Why the pass ended early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The text is not valid HCL.
    Invalid,
    /// Something is nested deeper than [`MAX_DEPTH`]; where that is.
    Deep(usize),
    /// A number in a text or a key that would take thousands of digits; where it is.
    LongNumber(usize),
}

type Step<T> = Result<T, Stop>;

/// A place in the source, as offsets in bytes.
pub type Span = (usize, usize);

pub struct Converter<'a> {
    text: &'a str,
    source: &'a [u8],
    at: usize,
    /// Line ends are white space here: inside brackets, calls and interpolations.
    free: bool,
    depth: usize,
    out: &'a mut Vec<u8>,
    /// Text that is not JSON yet: keys, labels and templates. Whoever pushes takes it off again.
    raw: String,
    /// Items of the bodies and objects that are open.
    items: Vec<Item>,
    /// Keys of blocks: type and labels, one after the other.
    path: Vec<assemble::Key>,
    spare: Vec<u8>,
    /// The first value that cannot be converted, although the text is valid.
    failure: Option<Failure>,
    /// Whether a number is so large that JSON has no form for it. That is found only after everything else.
    infinite: bool,
    unicode: Unicode,
}

/// A state of the output to go back to.
#[derive(Clone, Copy)]
struct Mark {
    out: usize,
    raw: usize,
    failed: bool,
    infinite: bool,
}

/// Appends the JSON of a configuration to `out`.
pub fn convert(text: &str, out: &mut Vec<u8>) -> Step<Result<(), Failure>> {
    let mut converter = Converter {
        text,
        source: text.as_bytes(),
        at: 0,
        free: false,
        depth: 0,
        out,
        raw: String::new(),
        items: Vec::new(),
        path: Vec::new(),
        spare: Vec::new(),
        failure: None,
        infinite: false,
        unicode: Unicode::default(),
    };
    converter.file()?;
    let infinite = converter.infinite.then_some(Failure { blocks: 0, kind: Kind::Infinite });
    Ok(converter.failure.or(infinite).map_or(Ok(()), Err))
}

impl Converter<'_> {
    /// The byte at a place, or 0 after the end.
    fn byte(&self, at: usize) -> u8 {
        self.source.get(at).copied().unwrap_or(0)
    }

    fn peek(&self) -> u8 {
        self.byte(self.at)
    }

    /// Takes one byte, which has to be this one.
    fn expect(&mut self, byte: u8) -> Step<()> {
        if self.peek() != byte {
            return Err(Stop::Invalid);
        }
        self.at += 1;
        Ok(())
    }

    fn mark(&self) -> Mark {
        Mark {
            out: self.out.len(),
            raw: self.raw.len(),
            failed: self.failure.is_some(),
            infinite: self.infinite,
        }
    }

    fn cut(&mut self, mark: Mark) {
        self.out.truncate(mark.out);
        self.raw.truncate(mark.raw);
        self.infinite = mark.infinite;
        if !mark.failed {
            self.failure = None;
        }
    }

    /// Goes one level down for `read`.
    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Step<T>) -> Step<T> {
        if self.depth == MAX_DEPTH {
            return Err(Stop::Deep(self.at));
        }
        self.depth += 1;
        let result = read(self)?;
        self.depth -= 1;
        Ok(result)
    }

    /// Reads something in which line ends do, or do not, count as white space.
    fn with_lines<T>(&mut self, free: bool, read: impl FnOnce(&mut Self) -> Step<T>) -> Step<T> {
        let before = core::mem::replace(&mut self.free, free);
        let result = read(self)?;
        self.free = before;
        Ok(result)
    }

    /// Skips white space and comments: what stands between two tokens.
    #[inline]
    fn space(&mut self) -> Step<()> {
        // Mostly a single space or none.
        if self.peek() == b' ' {
            self.at += 1;
        }
        if is(self.peek(), NAME | INSIDE_NAME) {
            Ok(())
        } else {
            self.more_space()
        }
    }

    fn more_space(&mut self) -> Step<()> {
        loop {
            match self.peek() {
                b' ' => self.at = skip_spaces(self.source, self.at),
                b'\t' => self.at += 1,
                b'/' if self.byte(self.at + 1) == b'*' => match self.text[self.at + 2..].find("*/")
                {
                    Some(length) => self.at += length + 4,
                    // It would be a division.
                    None => return Ok(()),
                },
                _ if self.free && self.line_end()? => {}
                _ => return Ok(()),
            }
        }
    }

    /// Takes the end of a line, with the comment before it, if that is next.
    fn line_end(&mut self) -> Step<bool> {
        match (self.peek(), self.byte(self.at + 1)) {
            (b'\n', _) => self.at += 1,
            (b'\r', b'\n') => self.at += 2,
            (b'#', _) | (b'/', b'/') => {
                self.at = (find_line_feed(self.source, self.at) + 1).min(self.source.len());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Takes a name if one is next.
    fn name(&mut self) -> Option<Span> {
        let from = self.at;
        if is(self.peek(), INSIDE_NAME) {
            return None;
        }
        loop {
            self.at = skip(self.source, self.at, NAME | INSIDE_NAME);
            if self.peek() < 0x80 {
                break;
            } else {
                let character = self.text[self.at..].chars().next()?;
                let allowed = if self.at == from {
                    self.unicode.starts_name(character)
                } else {
                    self.unicode.continues_name(character)
                };
                if !allowed {
                    break;
                }
                self.at += character.len_utf8();
            }
        }
        (self.at > from).then_some((from, self.at))
    }
}
