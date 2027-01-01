//! Strings in quotes, and the pieces of text in them.

use super::{
    expression::{Form, Read, Want},
    template::{End, Template},
    Converter, Step, Stop,
};
use alloc::string::String;

/// The first byte of U+0300. Text with no byte from here on is in its normal form already.
const MAY_NEED_NORMALIZING: u8 = 0xcc;

impl Converter<'_> {
    /// Reads a string from its opening quote on.
    pub(super) fn quoted(&mut self, want: Want) -> Step<Read> {
        let (from, start) = (self.at, self.raw.len());
        self.at += 1;
        if want == Want::Value && self.peek() == b'$' && self.byte(self.at + 1) == b'{' {
            if let Some(read) = self.single(from)? {
                return Ok(read);
            }
        }
        let mut template = Template::new(None, want != Want::Nothing, false);
        if self.at > from + 1 {
            // The first interpolation has been read and written.
            (template.mixed, template.trim) = (true, self.byte(self.at - 2) == b'~');
        }
        if self.parts(&mut template)? != End::Template {
            return Err(Stop::Invalid);
        }
        let form = if template.mixed { Form::Template(start) } else { Form::Plain(start) };
        Ok(Read::new(form, from, self.at))
    }

    /// Reads `${a}` at the start of a string. If the string ends with it, the value is that of `a`. Otherwise
    /// its text is written, and the rest of the string is still to be read.
    fn single(&mut self, from: usize) -> Step<Option<Read>> {
        let mark = self.mark();
        self.at += 2;
        if self.peek() == b'~' {
            self.at += 1;
        }
        let begin = self.at;
        let inner = self.with_lines(true, |converter| converter.unwritten(Want::Value))?;
        if self.peek() == b'~' {
            self.at += 1;
        }
        self.expect(b'}')?;
        if self.peek() == b'"' {
            self.at += 1;
            return Ok(Some(Read { from, to: self.at, ..inner }));
        }
        match inner.form {
            Form::Written => {
                self.cut(mark);
                self.write(Read { form: Form::Other, ..inner }, Want::Text)?;
            }
            Form::Conditional => {
                self.cut(mark);
                let after = core::mem::replace(&mut self.at, begin);
                self.with_lines(true, |converter| converter.expression(Want::Text))?;
                self.at = after;
            }
            _ => self.write(inner, Want::Text)?,
        }
        Ok(None)
    }

    /// Reads a string that has to be plain text, after its opening quote. The text goes to `raw`.
    pub(super) fn literal_text(&mut self) -> Step<()> {
        let found = self.scan()?;
        if self.peek() != b'"' {
            return Err(Stop::Invalid);
        }
        self.at += 1;
        let text = self.decoded(found);
        self.raw.push_str(&text);
        Ok(())
    }

    /// Reads a piece of text. Whether the string ended with it.
    pub(super) fn piece(&mut self, template: &mut Template) -> Step<bool> {
        let found = self.scan()?;
        template.last = self.raw.len();
        if template.write {
            let text = &self.text[found.from..found.to];
            if found.escapes || found.normalize {
                let text = self.decoded(found);
                self.unicode.normalize(&text, &mut self.raw);
                self.double_markers(template.last);
            } else {
                self.raw.push_str(text);
            }
            self.trim_start(template);
        }
        let ended = self.peek() == b'"';
        self.at += usize::from(ended);
        Ok(ended)
    }

    /// Takes off white space at the start of a piece that follows `~}`.
    pub(super) fn trim_start(&mut self, template: &mut Template) {
        if core::mem::take(&mut template.trim) {
            let piece = &self.raw[template.last..];
            let white = piece.len() - piece.trim_start().len();
            self.raw.drain(template.last..template.last + white);
        }
    }

    /// Goes to the end of a piece of text: a quote, `${` or `%{`.
    fn scan(&mut self) -> Step<Scanned> {
        let mut found = Scanned { from: self.at, to: 0, escapes: false, normalize: false };
        loop {
            match self.peek() {
                b'"' => break,
                b'\\' => {
                    found.escapes = true;
                    self.at += 2;
                }
                sign @ (b'$' | b'%') => match (self.byte(self.at + 1), self.byte(self.at + 2)) {
                    (b'{', _) => break,
                    (next, b'{') if next == sign => self.at += 3,
                    _ => self.at += 1,
                },
                b'\n' | b'\r' => return Err(Stop::Invalid),
                0 if self.at >= self.source.len() => return Err(Stop::Invalid),
                byte => {
                    found.normalize |= byte >= MAY_NEED_NORMALIZING;
                    self.at += 1;
                }
            }
        }
        found.to = self.at;
        if found.escapes {
            check_escapes(&self.text[found.from..found.to])?;
        }
        Ok(found)
    }

    /// What a piece of text means: escapes replaced, `${` for `$${`.
    fn decoded(&self, found: Scanned) -> String {
        let mut rest = &self.text[found.from..found.to];
        let mut text = String::with_capacity(rest.len());
        while let Some(at) = rest.find(['\\', '$', '%']) {
            text.push_str(&rest[..at]);
            rest = &rest[at..];
            let (character, length) = match rest.as_bytes() {
                [b'\\', ..] => escape(rest).unwrap_or(('\\', 1)),
                [b'$', b'$', b'{', ..] => ('$', 2),
                [b'%', b'%', b'{', ..] => ('%', 2),
                [sign, ..] => (char::from(*sign), 1),
                [] => break,
            };
            text.push(character);
            rest = &rest[length..];
        }
        text.push_str(rest);
        text
    }

    /// Writes `$${` for every `${` from a place in `raw` on, and the same for `%{`.
    fn double_markers(&mut self, from: usize) {
        if self.raw[from..].contains("${") || self.raw[from..].contains("%{") {
            let doubled = self.raw[from..].replace("${", "$${").replace("%{", "%%{");
            self.raw.truncate(from);
            self.raw.push_str(&doubled);
        }
    }
}

/// A piece of text in the source.
#[derive(Clone, Copy)]
struct Scanned {
    from: usize,
    to: usize,
    escapes: bool,
    normalize: bool,
}

fn check_escapes(piece: &str) -> Step<()> {
    let mut rest = piece;
    while let Some(at) = rest.find('\\') {
        let (_, length) = escape(&rest[at..]).ok_or(Stop::Invalid)?;
        rest = &rest[at + length..];
    }
    Ok(())
}

/// The character of an escape sequence and the length of the sequence.
pub fn escape(text: &str) -> Option<(char, usize)> {
    let digits = match text.as_bytes().get(1)? {
        b'n' => return Some(('\n', 2)),
        b'r' => return Some(('\r', 2)),
        b't' => return Some(('\t', 2)),
        b'"' => return Some(('"', 2)),
        b'\\' => return Some(('\\', 2)),
        b'u' => text.get(2..6)?,
        b'U' => text.get(2..10)?,
        _ => return None,
    };
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    Some((char::from_u32(u32::from_str_radix(digits, 16).ok()?)?, 2 + digits.len()))
}
