//! Heredocs: text over several lines, up to a line with nothing but the marker.

use super::{expression::Want, steps::Turn, template::Template, Converter, Step, Stop};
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

/// Whether the first line of a text has only the marker, and white space around it. Its length without its end,
/// which it has to have.
pub fn marker_line(text: &str, marker: &str) -> Option<usize> {
    let line = &text[..text.find('\n')?];
    let line = line.strip_suffix('\r').unwrap_or(line);
    let other = |character: char| character.is_whitespace() && character != '\r';
    (line.trim_matches(other) == marker).then_some(line.len())
}

/// How many characters of white space all lines of a heredoc begin with. Its pieces come with whether they are
/// text; `counted` gets to know of each whether it loses them.
pub fn indentation<'t>(
    pieces: impl Iterator<Item = (bool, &'t str)>,
    mut counted: impl FnMut(bool),
) -> usize {
    let mut line_start = true;
    let mut common = None;
    for (is_text, text) in pieces {
        let ends = is_text && text.ends_with('\n');
        let begins = core::mem::replace(&mut line_start, ends);
        // Lines of white space stay as they are.
        let blank = ends && text.trim_start().is_empty();
        counted(begins && is_text && !blank);
        if begins && !blank {
            let white = text.chars().take_while(|character| character.is_whitespace()).count();
            let white = if is_text { white } else { 0 };
            common = Some(common.map_or(white, |common: usize| common.min(white)));
        }
    }
    common.unwrap_or(0)
}

impl<'a> Converter<'a> {
    /// A heredoc from its `<<` on, up to the end of its marker. The line end after that stays.
    pub(super) fn heredoc(&mut self, want: Want) -> Step<Turn<'a>> {
        let begin = self.at;
        self.at += 2;
        let dedent = self.peek() == b'-';
        self.at += usize::from(dedent);
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        match (self.peek(), self.byte(self.at + 1)) {
            (b'\n', _) => self.at += 1,
            (b'\r', b'\n') => self.at += 2,
            _ => return Err(Stop::Invalid),
        }
        let marker = Some(&self.text[from..to]);
        self.parts(Template::new(begin, self.raw.len(), marker, want != Want::Nothing, dedent))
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
                    // The sign takes the next byte with it here, even if that is a carriage return.
                    (next, b'\r') if next != b'\n' => at += 2,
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
    pub(super) fn take_off_indentation(&mut self, parts: &[Part]) {
        let Some(first) = parts.first() else { return };
        let mut counted = Vec::with_capacity(parts.len());
        let pieces = parts.iter().map(|part| (part.text, &self.raw[part.from..part.to]));
        let common = indentation(pieces, |loses| counted.push(loses));
        if common == 0 {
            return;
        }
        let old = self.raw.split_off(first.from);
        for (part, counted) in parts.iter().zip(counted) {
            let text = &old[part.from - first.from..part.to - first.from];
            let skipped = if counted { self.unicode.visible_length(text, common) } else { 0 };
            self.raw.push_str(&text[skipped..]);
        }
    }
}
