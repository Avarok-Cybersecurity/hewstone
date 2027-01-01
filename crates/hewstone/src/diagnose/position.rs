//! Lines and columns. A column is one visible character, counted inside each token.

use super::token::{tokens, Token};
use crate::unicode::Unicode;
use alloc::vec::Vec;

pub struct Positions {
    tokens: Vec<Token>,
    unicode: Unicode,
}

impl Positions {
    pub(super) fn new(tokens: Vec<Token>, unicode: Unicode) -> Self {
        Self { tokens, unicode }
    }

    pub fn of(text: &str) -> Self {
        let unicode = Unicode::default();
        Self { tokens: tokens(text, &unicode), unicode }
    }

    /// Goes through places in the text. It is fast as long as they come in their order.
    pub fn reader<'a>(&'a self, text: &'a str) -> Reader<'a> {
        let mut reader = Reader { positions: self, text, at: 0, line: 1, column: 1 };
        reader.restart();
        reader
    }
}

/// Stands at a place whose line and column are known.
pub struct Reader<'a> {
    positions: &'a Positions,
    text: &'a str,
    at: usize,
    line: usize,
    column: usize,
}

impl Reader<'_> {
    fn restart(&mut self) {
        let mark = '\u{feff}';
        (self.at, self.line, self.column) = (0, 1, 1);
        if self.text.starts_with(mark) {
            self.at = mark.len_utf8();
        }
    }

    /// The line and the column of a place.
    pub fn at(&mut self, place: usize) -> (usize, usize) {
        if place < self.at {
            self.restart();
        }
        let between = &self.text[self.at..place.max(self.at)];
        if let Some(last) = between.rfind('\n') {
            self.line += between.bytes().filter(|byte| *byte == b'\n').count();
            (self.at, self.column) = (self.at + last + 1, 1);
        }
        let column = self.column + self.columns(place);
        if self.is_boundary(place) {
            (self.at, self.column) = (place, column);
        }
        (self.line, column)
    }

    /// Whether what follows is counted on its own.
    fn is_boundary(&self, place: usize) -> bool {
        let bytes = self.text.as_bytes();
        let ascii = |at: Option<usize>| at.and_then(|at| bytes.get(at)).is_none_or(u8::is_ascii);
        let tokens = &self.positions.tokens;
        (ascii(place.checked_sub(1)) && ascii(Some(place)))
            || tokens.binary_search_by_key(&place, |token| token.from).is_ok()
    }

    /// How many visible characters stand between here and a place on the same line.
    fn columns(&self, place: usize) -> usize {
        let (text, unicode) = (self.text, &self.positions.unicode);
        let mut from = self.at;
        if place <= from || text[from..place].is_ascii() {
            return place.saturating_sub(from);
        }
        let tokens = &self.positions.tokens;
        let first = tokens.partition_point(|token| token.to <= from);
        let mut count = 0;
        for token in tokens[first..].iter().take_while(|token| token.from < place) {
            for boundary in [token.from, token.to.min(place)] {
                if boundary > from {
                    count += unicode.count_visible(&text[from..boundary]);
                    from = boundary;
                }
            }
        }
        count + unicode.count_visible(&text[from..place])
    }
}
