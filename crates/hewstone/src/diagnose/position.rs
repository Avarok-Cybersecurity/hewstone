//! Lines and columns. A column is one visible character, counted inside each token.

use super::{
    label::wrong_escape,
    token::{tokens, Kind, Token},
    Span,
};
use crate::{convert::quoted::escape, unicode::Unicode};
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
        let (line, column, inside) = (1, 1, (0, 1));
        let mut reader = Reader { positions: self, text, at: 0, line, column, inside };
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
    /// The last place inside a string, on the line of `at`, and its column.
    inside: (usize, usize),
}

impl Reader<'_> {
    fn restart(&mut self) {
        let mark = '\u{feff}';
        (self.at, self.line, self.column, self.inside) = (0, 1, 1, (0, 1));
        if self.text.starts_with(mark) {
            self.at = mark.len_utf8();
        }
    }

    /// The line and the column of a place.
    pub fn at(&mut self, place: usize) -> (usize, usize) {
        match self.token_at(place) {
            // Only escape sequences have places inside a string.
            Some(token) if token.kind == Kind::Quoted && place < token.to => {
                self.inside(token, place)
            }
            last => self.at_boundary(place, last.is_some_and(|token| token.from == place)),
        }
    }

    /// The same for the end of a range.
    pub fn end_of(&mut self, (from, to): Span) -> (usize, usize) {
        match self.token_at(from) {
            Some(token) if token.kind == Kind::Quoted && token.from < from => {
                self.inside(token, to)
            }
            _ => self.at(to),
        }
    }

    /// The last token that begins at a place or before it.
    fn token_at(&self, place: usize) -> Option<Token> {
        let tokens = &self.positions.tokens;
        let after = tokens.partition_point(|token| token.from <= place);
        after.checked_sub(1).map(|last| tokens[last])
    }

    fn inside(&mut self, token: Token, place: usize) -> (usize, usize) {
        let (line, column) = self.at_boundary(token.from, true);
        if !(token.from..=place).contains(&self.inside.0) {
            self.inside = (token.from, column);
        }
        let (from, column) = self.inside;
        self.inside = (place, column + self.columns_to_escape(&self.text[from..place]));
        (line, self.inside.1)
    }

    /// The same where no string has to be looked into. `begins` if a token begins there.
    fn at_boundary(&mut self, place: usize, begins: bool) -> (usize, usize) {
        if place < self.at {
            self.restart();
        }
        let between = &self.text[self.at..place.max(self.at)];
        if let Some(last) = between.rfind('\n') {
            self.line += between.bytes().filter(|byte| *byte == b'\n').count();
            (self.at, self.column) = (self.at + last + 1, 1);
        }
        let column = self.column + self.columns(place);
        // What follows is counted on its own after a token, and between ASCII characters.
        let bytes = self.text.as_bytes();
        let ascii = |at: Option<usize>| at.and_then(|at| bytes.get(at)).is_none_or(u8::is_ascii);
        if begins || (ascii(place.checked_sub(1)) && ascii(Some(place))) {
            (self.at, self.column) = (place, column);
        }
        (self.line, column)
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

    /// The same in a string up to an escape sequence. There the sequences are counted on their own, so a mark
    /// after one is a character.
    fn columns_to_escape(&self, text: &str) -> usize {
        let (mut rest, mut count) = (text, 0);
        while let Some(at) = rest.find('\\') {
            count += self.positions.unicode.count_visible(&rest[..at]);
            let length = match escape(&rest[at..]) {
                Some((_, length)) => length,
                None => wrong_escape(&rest[at..]).0,
            };
            count += self.positions.unicode.count_visible(&rest[at..at + length]);
            rest = &rest[at + length..];
        }
        count + self.positions.unicode.count_visible(rest)
    }
}
