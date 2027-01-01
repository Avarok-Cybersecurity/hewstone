//! Expressions. Most are only checked, and then copied.

use super::{
    steps::{Frame, Turn},
    Converter, Mark, Span, Step,
};
use crate::failure::{Failure, Kind};
use crate::json::{push_escaped, push_string};

/// What an expression is read for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// Only whether it is valid, and where it ends.
    Nothing,
    /// Its JSON, at the end of `out`.
    Value,
    /// The same, but what can be written later is not written yet.
    Unwritten,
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

    /// Something that is copied.
    pub fn other(from: usize, to: usize) -> Self {
        Self::new(Form::Other, from, to)
    }

    pub fn is_literal(&self) -> bool {
        matches!(self.form, Form::Number | Form::Word | Form::Plain(_))
    }

    /// The same with an element or a member after it, which is fixed or has to be looked up.
    pub fn with_step(&self, fixed: bool, to: usize) -> Self {
        let path = fixed && matches!(self.form, Form::Name | Form::Path);
        Self::new(if path { Form::Path } else { Form::Other }, self.from, to)
    }
}

/// An expression that is being read.
#[derive(Clone, Copy)]
pub struct Expression {
    want: Want,
    /// Before anything of it was written.
    pub mark: Mark,
    from: usize,
    /// Whether line ends are white space around it.
    pub free: bool,
    /// There was an operator between two terms.
    more: bool,
    /// How many `-` and `!` stand before the term that is read now, and where that began.
    signs: usize,
    term: usize,
    /// After `.*` only members can follow, up to the next bracket.
    pub members_only: bool,
}

/// A conditional of which the condition has been read.
#[derive(Clone, Copy)]
pub struct Branch {
    condition: Read,
    text: bool,
    /// Once the first result has been read: where `%{else}` and what follows it begin in `raw`.
    last: Option<(usize, usize)>,
}

impl<'a> Converter<'a> {
    pub(super) fn begin(&mut self, want: Want) -> Step<Expression> {
        self.space()?;
        Ok(Expression {
            want,
            mark: self.mark(),
            from: self.at,
            free: self.free,
            more: false,
            signs: 0,
            term: self.at,
            members_only: false,
        })
    }

    /// The operators before a term, and the term or its beginning.
    pub(super) fn operand(&mut self, now: &mut Expression) -> Step<Turn<'a>> {
        (now.signs, now.term, now.members_only) = (0, self.at, false);
        while matches!(self.peek(), b'-' | b'!') {
            self.at += 1;
            now.signs += 1;
            self.space()?;
        }
        self.primary(if now.more || now.signs > 0 { Want::Nothing } else { now.want })
    }

    /// What follows a term: an operator with the next term, a question mark, or nothing. Which operator binds
    /// tighter does not matter for a copy.
    pub(super) fn after_operand(&mut self, now: &mut Expression, mut read: Read) -> Step<Turn<'a>> {
        if now.signs > 0 {
            let form = match read.form {
                Form::Number | Form::Word if now.signs == 1 => Form::Signed((read.from, read.to)),
                _ => Form::Other,
            };
            read = Read::new(form, now.term, read.to);
        }
        let length = match (self.peek(), self.byte(self.at + 1)) {
            // A comment that ends the line.
            (b'/', b'/') => 0,
            (b'=' | b'!' | b'<' | b'>', b'=') | (b'&', b'&') | (b'|', b'|') => 2,
            (b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>', _) => 1,
            _ => 0,
        };
        if length > 0 {
            self.cut(now.mark);
            self.at += length;
            self.space()?;
            now.more = true;
            return Ok(Turn::Operand);
        }
        if now.more {
            read = Read::other(now.from, read.to);
        }
        if self.peek() != b'?' {
            return self.finish(now, read);
        }
        self.cut(now.mark);
        self.at += 1;
        let text = now.want == Want::Text;
        if text {
            self.raw.push_str("%{if ");
            self.raw.push_str(&self.text[read.from..read.to]);
            self.raw.push('}');
        }
        self.branch(Branch { condition: read, text, last: None })
    }

    fn branch(&self, branch: Branch) -> Step<Turn<'a>> {
        let want = if branch.text { Want::Text } else { Want::Nothing };
        Ok(Turn::Ask(Frame::Branch(branch), want))
    }

    pub(super) fn after_branch(&mut self, branch: Branch, read: Read) -> Step<Turn<'a>> {
        let Some((marker, text)) = branch.last else {
            self.expect(b':')?;
            let marker = self.raw.len();
            if branch.text {
                self.raw.push_str("%{else}");
            }
            return self.branch(Branch { last: Some((marker, self.raw.len())), ..branch });
        };
        if branch.text {
            if self.raw.len() == text {
                self.raw.truncate(marker);
            }
            self.raw.push_str("%{endif}");
        }
        Ok(Turn::Whole(Read::new(Form::Conditional, branch.condition.from, read.to)))
    }

    /// Ends an expression that has been read.
    pub(super) fn finish(&mut self, now: &Expression, read: Read) -> Step<Turn<'a>> {
        self.write(read, now.want)?;
        Ok(Turn::Whole(read))
    }

    /// Writes what has been read and is not written yet.
    pub(super) fn write(&mut self, read: Read, want: Want) -> Step<()> {
        let Read { form, copy: (from, to), .. } = read;
        match (want, form) {
            (Want::Nothing | Want::Unwritten, _) | (Want::Value, Form::Written) => {}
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
