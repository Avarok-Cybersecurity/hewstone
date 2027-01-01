//! Expressions. Most are only checked, and then copied.

use super::{Converter, Span, Step};
use crate::failure::{Failure, Kind};
use crate::json::{push_escaped, push_string};

/// What an expression is read for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// Only whether it is valid, and where it ends.
    Nothing,
    /// Its JSON, at the end of `out`.
    Value,
    /// The text it has inside a template or as a key, at the end of `raw`.
    Text,
}

/// What has been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Number,
    /// `true`, `false` or `null`.
    Word,
    Name,
    /// A name with only fixed steps after it: `a.b`, `a[0]`.
    Path,
    /// A string without interpolation. The text is in `raw` from here on, if it was wanted.
    Plain(usize),
    /// A template. Its text is in `raw` from here on, if it was wanted.
    Template(usize),
    /// An array or an object; written already, if a value was wanted.
    Written,
    /// `-` or `!` before a literal.
    Signed(Span),
    /// A condition with its two results. As text it is written in another way, by reading it again.
    Conditional,
    /// Everything else, which is copied.
    Other,
}

/// What an expression was, and where its source is.
#[derive(Clone, Copy, Debug)]
pub struct Read {
    pub form: Form,
    pub from: usize,
    pub to: usize,
    /// The source that a copy takes. For `"${a}"` it is `a`.
    pub copy: Span,
}

impl Read {
    pub fn new(form: Form, from: usize, to: usize) -> Self {
        Self { form, from, to, copy: (from, to) }
    }
}

impl Converter<'_> {
    /// Reads an expression and writes what is wanted of it. The space after it is taken too.
    pub(super) fn expression(&mut self, want: Want) -> Step<Read> {
        let read = self.unwritten(want)?;
        self.write(read, want)?;
        Ok(read)
    }

    /// Reads an expression. What can be written later is left to [`Self::write`].
    pub(super) fn unwritten(&mut self, want: Want) -> Step<Read> {
        self.deeper(|converter| {
            converter.space()?;
            let mark = converter.mark();
            let read = converter.operations(want)?;
            converter.space()?;
            if converter.peek() != b'?' {
                return Ok(read);
            }
            converter.cut(mark);
            converter.conditional(read, want)
        })
    }

    /// Writes what has been read and is not written yet.
    pub(super) fn write(&mut self, read: Read, want: Want) -> Step<()> {
        let Read { form, copy: (from, to), .. } = read;
        match (want, form) {
            (Want::Nothing, _) | (Want::Value, Form::Written) => {}
            (Want::Value, Form::Number) => self.write_number((from, to)),
            (Want::Value, Form::Word) => self.out.extend_from_slice(&self.source[from..to]),
            (Want::Value, Form::Plain(start) | Form::Template(start)) => {
                push_string(self.out, &self.raw.as_bytes()[start..]);
                self.raw.truncate(start);
            }
            (Want::Value, Form::Signed(operand)) => self.write_signed(read, operand),
            (Want::Value, Form::Name | Form::Path | Form::Conditional | Form::Other) => {
                self.out.extend_from_slice(b"\"${");
                push_escaped(self.out, &self.source[from..to]);
                self.out.extend_from_slice(b"}\"");
            }
            (Want::Text, Form::Number) => self.push_plain_number((from, to))?,
            (Want::Text, Form::Word) => self.raw.push_str(&self.text[from..to]),
            (Want::Text, Form::Plain(_) | Form::Template(_) | Form::Conditional) => {}
            (Want::Text, _) => {
                self.raw.push_str("${");
                self.raw.push_str(&self.text[from..to]);
                self.raw.push('}');
            }
        }
        Ok(())
    }

    /// A conditional, from its question mark on.
    fn conditional(&mut self, condition: Read, want: Want) -> Step<Read> {
        self.at += 1;
        let inner = if want == Want::Text { Want::Text } else { Want::Nothing };
        if want == Want::Text {
            self.raw.push_str("%{if ");
            self.raw.push_str(&self.text[condition.from..condition.to]);
            self.raw.push('}');
        }
        self.expression(inner)?;
        self.expect(b':')?;
        let marker = self.raw.len();
        if want == Want::Text {
            self.raw.push_str("%{else}");
        }
        let text = self.raw.len();
        let last = self.expression(inner)?;
        if want == Want::Text {
            if self.raw.len() == text {
                self.raw.truncate(marker);
            }
            self.raw.push_str("%{endif}");
        }
        Ok(Read::new(Form::Conditional, condition.from, last.to))
    }

    /// Terms with operators between them. Which binds tighter does not matter for a copy.
    fn operations(&mut self, want: Want) -> Step<Read> {
        let mark = self.mark();
        let first = self.signed(want)?;
        let mut read = first;
        loop {
            self.space()?;
            let length = match (self.peek(), self.byte(self.at + 1)) {
                // A comment that ends the line.
                (b'/', b'/') => return Ok(read),
                (b'=' | b'!' | b'<' | b'>', b'=') | (b'&', b'&') | (b'|', b'|') => 2,
                (b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>', _) => 1,
                _ => return Ok(read),
            };
            self.cut(mark);
            self.at += length;
            self.space()?;
            let next = self.signed(Want::Nothing)?;
            read = Read::new(Form::Other, first.from, next.to);
        }
    }

    /// A term with the operators before it.
    fn signed(&mut self, want: Want) -> Step<Read> {
        let from = self.at;
        let mut signs = 0;
        while matches!(self.peek(), b'-' | b'!') {
            self.at += 1;
            signs += 1;
            self.space()?;
        }
        if signs == 0 {
            return self.term(want);
        }
        let term = self.term(Want::Nothing)?;
        let form = match term.form {
            Form::Number | Form::Word if signs == 1 => Form::Signed((term.from, term.to)),
            _ => Form::Other,
        };
        Ok(Read::new(form, from, term.to))
    }

    /// The only thing that is ever computed.
    fn write_signed(&mut self, read: Read, (from, to): Span) {
        let operand = &self.source[from..to];
        let (whole_from, whole_to) = read.copy;
        let minus = self.source[whole_from] == b'-';
        let kind = match (minus, operand) {
            (_, b"null") => Kind::Null { from: whole_from, to: whole_to },
            (true, b"true" | b"false") => Kind::Operand { from, to, required: "number" },
            (false, b"true") => return self.out.extend_from_slice(b"false"),
            (false, b"false") => return self.out.extend_from_slice(b"true"),
            (false, _) => Kind::Operand { from, to, required: "bool" },
            (true, _) => {
                self.out.push(b'-');
                return self.write_number((from, to));
            }
        };
        self.out.extend_from_slice(b"null");
        self.failure.get_or_insert(Failure { blocks: 0, kind });
    }
}
