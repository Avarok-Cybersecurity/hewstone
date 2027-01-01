//! Heredocs: text over several lines, up to a line with nothing but the marker.

use super::{
    expression::{Form, Want},
    template::{End, Template},
    Converter, Step, Stop,
};
use crate::bytes::{self, COMPOSED, HEREDOC};
use alloc::vec::Vec;

/// A part of a template in `raw`.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub from: usize,
    pub to: usize,
    /// A piece of text, and not an interpolation or a directive.
    pub text: bool,
}

/// Whether the first line of a text has only the marker. Its length, without what follows the marker. The line
/// has to have an end.
pub fn marker_line(text: &str, marker: &str) -> Option<usize> {
    let line = &text[..text.find('\n')?];
    let line = line.strip_suffix('\r').unwrap_or(line);
    let other = |character: char| character.is_whitespace() && character != '\r';
    let line = line.trim_end_matches(other);
    (line.trim_start_matches(other) == marker).then_some(line.len())
}

impl Converter<'_> {
    /// Reads a heredoc from its `<<` on, up to the end of its marker. The line end after that stays.
    pub(super) fn heredoc(&mut self, want: Want) -> Step<Form> {
        self.at += 2;
        let dedent = self.peek() == b'-';
        self.at += usize::from(dedent);
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        match (self.peek(), self.byte(self.at + 1)) {
            (b'\n', _) => self.at += 1,
            (b'\r', b'\n') => self.at += 2,
            _ => return Err(Stop::Invalid),
        }
        let start = self.raw.len();
        let text = self.text;
        let mut template = Template::new(Some(&text[from..to]), want != Want::Nothing, dedent);
        if self.parts(&mut template)? != End::Template {
            return Err(Stop::Invalid);
        }
        if let Some(parts) = template.parts {
            self.take_off_indentation(&parts);
        }
        // Not the same as a plain string: it is no key of an element.
        Ok(if template.mixed { Form::Template(start) } else { Form::Plain(start) })
    }

    /// Reads the text up to the next `${` or `%{`, each line as a piece of its own. Whether the heredoc ended.
    pub(super) fn lines(&mut self, template: &mut Template) -> Step<bool> {
        template.last = self.raw.len();
        loop {
            if template.line_start {
                let length =
                    template.marker.and_then(|marker| marker_line(&self.text[self.at..], marker));
                if let Some(length) = length {
                    self.at += length;
                    return Ok(true);
                }
            }
            let (length, normalize) = self.line_length()?;
            if length == 0 {
                return Ok(false);
            }
            template.last = self.raw.len();
            let piece = &self.text[self.at..self.at + length];
            self.at += length;
            template.line_start = piece.ends_with('\n');
            if template.write {
                if normalize {
                    self.unicode.normalize(piece, &mut self.raw);
                } else {
                    self.raw.push_str(piece);
                }
                self.trim_start(template);
                let part = Part { from: template.last, to: self.raw.len(), text: true };
                template.parts.iter_mut().for_each(|parts| parts.push(part));
            }
            if !template.line_start {
                return Ok(false);
            }
        }
    }

    /// The length of the text up to `${`, `%{` or the end of the line, which is part of it.
    fn line_length(&self) -> Step<(usize, bool)> {
        let rest = &self.source[self.at..];
        // Most lines are plain text.
        let (mut at, mut normalize) = (bytes::find(rest, 0, HEREDOC | COMPOSED), false);
        let byte = |at: usize| rest.get(at).copied().unwrap_or(0);
        loop {
            match byte(at) {
                b'\n' => return Ok((at + 1, normalize)),
                b'\r' if byte(at + 1) == b'\n' => at += 1,
                b'\r' => return Err(Stop::Invalid),
                sign @ (b'$' | b'%') => match (byte(at + 1), byte(at + 2)) {
                    (b'{', _) => return Ok((at, normalize)),
                    (next, b'{') if next == sign => {
                        at = bytes::find(rest, at + 3, HEREDOC | COMPOSED)
                    }
                    _ => at = bytes::find(rest, at + 1, HEREDOC | COMPOSED),
                },
                0 if at >= rest.len() => return Err(Stop::Invalid),
                _ => {
                    normalize = true;
                    at = bytes::find(rest, at, HEREDOC);
                }
            }
        }
    }

    /// Takes the white space that all lines begin with off each of them. Lines of white space stay as they are.
    fn take_off_indentation(&mut self, parts: &[Part]) {
        let Some(first) = parts.first() else { return };
        let mut line_start = true;
        let mut common = usize::MAX;
        // Of each part, whether it is a piece that loses its indentation.
        let counted: Vec<bool> = parts
            .iter()
            .map(|part| {
                let text = &self.raw[part.from..part.to];
                let begins = core::mem::replace(&mut line_start, part.text && text.ends_with('\n'));
                if !begins {
                    return false;
                }
                let white = text.chars().take_while(|character| character.is_whitespace()).count();
                if part.text && text.ends_with('\n') && text.trim_start().is_empty() {
                    return false;
                }
                common = common.min(if part.text { white } else { 0 });
                part.text
            })
            .collect();
        if common == 0 || common == usize::MAX {
            return;
        }
        let old = self.raw.split_off(first.from);
        for (part, counted) in parts.iter().zip(counted) {
            let text = &old[part.from - first.from..part.to - first.from];
            let skipped =
                if counted { text.chars().take(common).map(char::len_utf8).sum() } else { 0 };
            self.raw.push_str(&text[skipped..]);
        }
    }
}
