//! Terms: what stands between operators.

use super::{
    expression::{Expression, Form, Read, Want},
    steps::{Frame, Turn},
    Converter, Step, Stop,
};

impl<'a> Converter<'a> {
    /// Everything that follows a term: elements, members and all members.
    pub(super) fn after_term(&mut self, now: &mut Expression, mut read: Read) -> Step<Turn<'a>> {
        loop {
            self.space()?;
            let fixed = match self.peek() {
                b'.' if self.byte(self.at + 1) != b'.' => self.member(now)?,
                b'[' => {
                    now.members_only = false;
                    self.at += 1;
                    if !self.all_elements()? {
                        self.cut(now.mark);
                        self.free = true;
                        return Ok(Turn::Ask(Frame::Element(read), Want::Nothing));
                    }
                    false
                }
                _ => return self.after_operand(now, read),
            };
            self.cut(now.mark);
            read = read.with_step(fixed, self.at);
        }
    }

    /// A member from its dot on. Whether it is a fixed one.
    fn member(&mut self, now: &mut Expression) -> Step<bool> {
        self.at += 1;
        self.space()?;
        if self.peek() == b'*' && !now.members_only {
            self.at += 1;
            now.members_only = true;
            return Ok(false);
        }
        if !self.peek().is_ascii_digit() {
            return self.name().map(|_| true).ok_or(Stop::Invalid);
        }
        let from = self.at;
        self.number()?;
        if self.source[from..self.at].contains(&b'.') {
            return Err(Stop::Invalid);
        }
        Ok(true)
    }

    /// Takes `*]` if that is what follows an opening bracket. Line ends count here as they do around the brackets.
    fn all_elements(&mut self) -> Step<bool> {
        let before = self.at;
        self.space()?;
        let star = self.peek() == b'*';
        if star {
            self.at += 1;
            self.space()?;
            self.expect(b']')?;
        } else {
            self.at = before;
        }
        Ok(star)
    }

    /// A term, or its beginning if there are expressions inside it.
    pub(super) fn primary(&mut self, want: Want) -> Step<Turn<'a>> {
        let from = self.at;
        let form = match self.peek() {
            b'"' => return self.quoted(want),
            b'<' if self.byte(from + 1) == b'<' => return self.heredoc(want),
            b'(' => {
                self.at += 1;
                self.free = true;
                return Ok(Turn::Ask(Frame::Parentheses(from), Want::Nothing));
            }
            b'[' => return self.array(want),
            b'{' => return self.object(want),
            b'0'..=b'9' => {
                self.number()?;
                Form::Number
            }
            _ => {
                let (from, to) = self.name().ok_or(Stop::Invalid)?;
                self.space()?;
                if self.peek() == b'(' || self.source[self.at..].starts_with(b"::") {
                    return self.call(from);
                }
                self.at = to;
                match &self.source[from..to] {
                    b"true" | b"false" | b"null" => Form::Word,
                    _ => Form::Name,
                }
            }
        };
        Ok(Turn::Term(Read::new(form, from, self.at)))
    }
}
