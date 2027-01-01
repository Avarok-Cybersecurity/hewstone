//! Arrays, objects, `for` expressions and calls: everything between brackets.

use super::{
    assemble::{Item, Key},
    expression::{Form, Want},
    Converter, Step, Stop,
};
use crate::json::push_string;

impl Converter<'_> {
    pub(super) fn array(&mut self, want: Want) -> Step<Form> {
        self.at += 1;
        self.with_lines(true, |converter| {
            converter.space()?;
            if converter.word(b"for") {
                converter.for_expression(b']')?;
                return Ok(Form::Other);
            }
            let inner = if want == Want::Value { want } else { Want::Nothing };
            if inner == Want::Value {
                converter.out.push(b'[');
            }
            let mut first = true;
            while converter.peek() != b']' {
                if inner == Want::Value && !first {
                    converter.out.push(b',');
                }
                first = false;
                converter.expression(inner)?;
                converter.comma_before(b']')?;
            }
            converter.at += 1;
            if inner == Want::Value {
                converter.out.push(b']');
            }
            Ok(Form::Written)
        })
        .map(|form| if want == Want::Text { Form::Other } else { form })
    }

    /// Takes a comma with the space around it, unless the closing bracket is next.
    fn comma_before(&mut self, close: u8) -> Step<()> {
        self.space()?;
        if self.peek() != close {
            self.expect(b',')?;
            self.space()?;
        }
        Ok(())
    }

    pub(super) fn object(&mut self, want: Want) -> Step<Form> {
        self.at += 1;
        self.with_lines(true, Self::space)?;
        if self.word(b"for") {
            self.with_lines(true, |converter| converter.for_expression(b'}'))?;
            return Ok(Form::Other);
        }
        let value = want == Want::Value;
        let (open, first, path, raw) =
            (self.out.len(), self.items.len(), self.path.len(), self.raw.len());
        if value {
            self.out.push(b'{');
        }
        self.with_lines(false, |converter| {
            while converter.peek() != b'}' {
                converter.object_item(value, first)?;
                converter.space()?;
                let separated = if converter.peek() == b',' {
                    converter.at += 1;
                    true
                } else {
                    converter.line_end()?
                };
                converter.with_lines(true, Self::space)?;
                if !separated && converter.peek() != b'}' {
                    return Err(Stop::Invalid);
                }
            }
            converter.at += 1;
            Ok(())
        })?;
        if value {
            self.end_object(first, open);
        }
        self.path.truncate(path);
        self.raw.truncate(raw);
        Ok(if want == Want::Text { Form::Other } else { Form::Written })
    }

    fn object_item(&mut self, value: bool, first: usize) -> Step<()> {
        let start = self.raw.len();
        let read = self.expression(if value { Want::Text } else { Want::Nothing })?;
        match (self.peek(), self.byte(self.at + 1)) {
            (b'=', b'=' | b'>') | (b':', b':') => return Err(Stop::Invalid),
            (b'=' | b':', _) => self.at += 1,
            _ => return Err(Stop::Invalid),
        }
        if !value {
            self.expression(Want::Nothing)?;
            return Ok(());
        }
        let key = if matches!(read.form, Form::Name | Form::Path | Form::Word) {
            self.raw.truncate(start);
            Key { from: read.from, to: read.to, source: true }
        } else {
            Key { from: start, to: self.raw.len(), source: false }
        };
        let path = self.path.len();
        self.path.push(key);
        if self.items.len() > first {
            self.out.push(b',');
        }
        let from = self.out.len();
        let text = if key.source { self.source } else { self.raw.as_bytes() };
        push_string(self.out, &text[key.from..key.to]);
        self.out.push(b':');
        self.expression(Want::Value)?;
        self.items.push(Item { path: (path, path + 1), block: false, from, to: self.out.len() });
        Ok(())
    }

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

    /// From the word `for` up to and with the closing bracket.
    fn for_expression(&mut self, close: u8) -> Step<()> {
        self.for_names()?;
        self.expression(Want::Nothing)?;
        self.expect(b':')?;
        self.expression(Want::Nothing)?;
        if close == b'}' {
            if !self.source[self.at..].starts_with(b"=>") {
                return Err(Stop::Invalid);
            }
            self.at += 2;
            self.expression(Want::Nothing)?;
            if self.source[self.at..].starts_with(b"...") {
                self.at += 3;
                self.space()?;
            }
        }
        if self.word(b"if") {
            self.keyword(b"if")?;
            self.expression(Want::Nothing)?;
        }
        self.expect(close)
    }

    /// The rest of a call after its first name.
    pub(super) fn call(&mut self) -> Step<Form> {
        while self.peek() == b':' {
            self.expect(b':')?;
            self.expect(b':')?;
            self.space()?;
            self.name().ok_or(Stop::Invalid)?;
            self.space()?;
        }
        self.expect(b'(')?;
        self.with_lines(true, |converter| {
            converter.space()?;
            while converter.peek() != b')' {
                converter.expression(Want::Nothing)?;
                if converter.source[converter.at..].starts_with(b"...") {
                    converter.at += 3;
                    converter.space()?;
                    break;
                }
                converter.comma_before(b')')?;
            }
            converter.expect(b')')
        })?;
        Ok(Form::Other)
    }
}
