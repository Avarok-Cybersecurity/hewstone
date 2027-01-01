//! `for` expressions and calls. Both are only checked, and then copied.

use super::{
    expression::{Read, Want},
    steps::{Frame, Turn},
    Converter, Step, Stop,
};

pub struct For {
    from: usize,
    close: u8,
    part: Part,
}

/// What is read now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Collection,
    /// The value, or the key if it has one.
    First,
    Value,
    Condition,
}

pub struct Call {
    from: usize,
}

impl<'a> Converter<'a> {
    /// Whether this word is next. Nothing is taken.
    pub(super) fn word(&mut self, word: &[u8]) -> bool {
        let from = self.at;
        let found = self.name().is_some_and(|(from, to)| &self.source[from..to] == word);
        self.at = from;
        found
    }

    /// Takes this word.
    pub(super) fn keyword(&mut self, word: &[u8]) -> Step<()> {
        self.space()?;
        let found = self.name().filter(|(from, to)| &self.source[*from..*to] == word);
        found.map(|_| ()).ok_or(Stop::Invalid)
    }

    /// The names of a `for` up to and with `in`, each with the space around it.
    pub(super) fn for_names(&mut self) -> Step<(super::Span, Option<super::Span>)> {
        self.keyword(b"for")?;
        self.space()?;
        let first = self.name().ok_or(Stop::Invalid)?;
        self.space()?;
        let mut second = None;
        if self.peek() == b',' {
            self.at += 1;
            self.space()?;
            second = Some(self.name().ok_or(Stop::Invalid)?);
        }
        self.keyword(b"in")?;
        Ok((first, second))
    }

    /// A `for` in brackets, from that word on.
    pub(super) fn for_expression(&mut self, from: usize, close: u8) -> Step<Turn<'a>> {
        self.free = true;
        self.for_names()?;
        self.for_part(For { from, close, part: Part::Collection })
    }

    fn for_part(&self, part: For) -> Step<Turn<'a>> {
        Ok(Turn::Ask(Frame::For(part), Want::Nothing))
    }

    pub(super) fn after_for_part(&mut self, read: For) -> Step<Turn<'a>> {
        let next = match read.part {
            Part::Collection => {
                self.expect(b':')?;
                Part::First
            }
            Part::First if read.close == b'}' => {
                self.expect(b'=')?;
                self.expect(b'>')?;
                Part::Value
            }
            Part::First | Part::Value => {
                if read.close == b'}' && self.source[self.at..].starts_with(b"...") {
                    self.at += 3;
                    self.space()?;
                }
                if !self.word(b"if") {
                    return self.end_for(read);
                }
                self.keyword(b"if")?;
                Part::Condition
            }
            Part::Condition => return self.end_for(read),
        };
        self.for_part(For { part: next, ..read })
    }

    fn end_for(&mut self, read: For) -> Step<Turn<'a>> {
        self.expect(read.close)?;
        Ok(Turn::Term(Read::other(read.from, self.at)))
    }

    /// The rest of a call after its first name, which begins at `from`.
    pub(super) fn call(&mut self, from: usize) -> Step<Turn<'a>> {
        while self.peek() == b':' {
            self.expect(b':')?;
            self.expect(b':')?;
            self.space()?;
            self.name().ok_or(Stop::Invalid)?;
            self.space()?;
        }
        self.expect(b'(')?;
        self.free = true;
        self.space()?;
        self.next_argument(Call { from })
    }

    fn next_argument(&mut self, call: Call) -> Step<Turn<'a>> {
        if self.peek() != b')' {
            return Ok(Turn::Ask(Frame::Call(call), Want::Nothing));
        }
        self.at += 1;
        Ok(Turn::Term(Read::other(call.from, self.at)))
    }

    pub(super) fn after_argument(&mut self, call: Call) -> Step<Turn<'a>> {
        if !self.source[self.at..].starts_with(b"...") {
            self.comma_before(b')')?;
            return self.next_argument(call);
        }
        self.at += 3;
        self.space()?;
        self.expect(b')')?;
        Ok(Turn::Term(Read::other(call.from, self.at)))
    }
}
