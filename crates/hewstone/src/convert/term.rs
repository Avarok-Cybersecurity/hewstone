//! Terms: what stands between operators.

use super::{
    expression::{Form, Read, Want},
    Converter, Step, Stop,
};

impl Converter<'_> {
    /// A term with everything that follows it: elements, members and all members.
    pub(super) fn term(&mut self, want: Want) -> Step<Read> {
        let mark = self.mark();
        let mut read = self.primary(want)?;
        // After `.*` only members can follow, up to the next bracket.
        let mut members_only = false;
        loop {
            self.space()?;
            let fixed = match self.peek() {
                b'.' if self.byte(self.at + 1) != b'.' => {
                    self.at += 1;
                    self.space()?;
                    if self.peek() == b'*' && !members_only {
                        self.at += 1;
                        members_only = true;
                        false
                    } else if self.peek().is_ascii_digit() {
                        let from = self.at;
                        self.number()?;
                        if self.source[from..self.at].contains(&b'.') {
                            return Err(Stop::Invalid);
                        }
                        true
                    } else {
                        self.name().ok_or(Stop::Invalid)?;
                        true
                    }
                }
                b'[' => {
                    members_only = false;
                    self.at += 1;
                    self.element()?
                }
                _ => return Ok(read),
            };
            self.cut(mark);
            let form = if fixed && matches!(read.form, Form::Name | Form::Path) {
                Form::Path
            } else {
                Form::Other
            };
            read = Read::new(form, read.from, self.at);
        }
    }

    /// What is in the brackets after a term, with the closing one. Whether it is a literal.
    fn element(&mut self) -> Step<bool> {
        // `[*]` stands on one line.
        self.with_lines(false, Self::space)?;
        if self.peek() == b'*' {
            self.at += 1;
            self.with_lines(false, Self::space)?;
            self.expect(b']')?;
            return Ok(false);
        }
        let key = self.with_lines(true, |converter| converter.expression(Want::Nothing))?;
        self.expect(b']')?;
        Ok(matches!(key.form, Form::Number | Form::Word | Form::Plain(_)))
    }

    fn primary(&mut self, want: Want) -> Step<Read> {
        let from = self.at;
        let form = match self.peek() {
            b'"' => return self.quoted(want),
            b'<' if self.byte(from + 1) == b'<' => self.heredoc(want)?,
            b'(' => {
                self.at += 1;
                self.with_lines(true, |converter| converter.expression(Want::Nothing))?;
                self.expect(b')')?;
                Form::Other
            }
            b'[' => self.array(want)?,
            b'{' => self.object(want)?,
            b'0'..=b'9' => {
                self.number()?;
                Form::Number
            }
            _ => {
                let (from, to) = self.name().ok_or(Stop::Invalid)?;
                self.space()?;
                match self.peek() {
                    b'(' => self.call()?,
                    b':' if self.byte(self.at + 1) == b':' => self.call()?,
                    _ => {
                        self.at = to;
                        let word = matches!(&self.source[from..to], b"true" | b"false" | b"null");
                        if word {
                            Form::Word
                        } else {
                            Form::Name
                        }
                    }
                }
            }
        };
        Ok(Read::new(form, from, self.at))
    }
}
