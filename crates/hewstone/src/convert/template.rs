//! What strings and heredocs have in common: text with interpolations and directives.

use super::{
    directive::Directive,
    expression::{Form, Read, Want},
    heredoc::Part,
    steps::{Frame, Turn},
    Converter, Span, Step, Stop,
};
use alloc::vec::Vec;

/// A template that is being read.
pub struct Template<'a> {
    from: usize,
    /// Where its text begins in `raw`.
    start: usize,
    /// The end marker of a heredoc; a string has none.
    pub marker: Option<&'a str>,
    /// Whether its text is wanted.
    pub write: bool,
    /// The parts one after the other, for heredocs whose indentation is taken off.
    pub parts: Option<Vec<Part>>,
    /// The last marker ended with `~`, so the next piece of text loses the white space at its start.
    pub trim: bool,
    /// Where the last piece of text begins in `raw`.
    pub last: usize,
    /// The next character begins a line of the heredoc.
    pub line_start: bool,
    /// There is something besides text.
    pub mixed: bool,
    /// The directives that have no end yet.
    pub open: Vec<Directive>,
}

/// A template that waits for an expression.
pub struct Waiting<'a> {
    pub template: Template<'a>,
    pub sequence: Sequence,
}

/// What the expression belongs to.
pub enum Sequence {
    /// With the place of its text in `raw`.
    Interpolation(usize),
    If,
    /// With the names of its variables.
    For(Span, Option<Span>),
}

impl<'a> Converter<'a> {
    /// Reads parts up to the next expression or the end of the template.
    pub(super) fn parts(&mut self, mut template: Template<'a>) -> Step<Turn<'a>> {
        loop {
            let ended = if template.marker.is_some() {
                self.lines(&mut template)?
            } else {
                self.piece(&mut template)?
            };
            if ended {
                return self.end_template(template);
            }
            // Here stands `${` or `%{`.
            let directive = self.peek() == b'%';
            template.mixed = true;
            template.trim = false;
            template.line_start = false;
            self.at += 2;
            if self.peek() == b'~' {
                self.at += 1;
                self.trim_end(&mut template);
            }
            self.free = true;
            let sequence = if directive {
                self.directive(&mut template)?
            } else {
                Some(Sequence::Interpolation(self.raw.len()))
            };
            let Some(sequence) = sequence else { continue };
            let text = template.write && matches!(sequence, Sequence::Interpolation(_));
            let want = if text { Want::Text } else { Want::Nothing };
            return Ok(Turn::Ask(Frame::Template(Waiting { template, sequence }), want));
        }
    }

    /// Goes on after the expression of an interpolation or a directive.
    pub(super) fn after_sequence(&mut self, waiting: Waiting<'a>, read: Read) -> Step<Turn<'a>> {
        let Waiting { mut template, sequence } = waiting;
        self.end_marker(&mut template)?;
        match sequence {
            Sequence::Interpolation(from) => template.part(from, self.raw.len()),
            sequence => self.open_directive(&mut template, sequence, read)?,
        }
        self.parts(template)
    }

    fn end_template(&mut self, template: Template<'a>) -> Step<Turn<'a>> {
        if !template.open.is_empty() {
            return Err(Stop::Invalid);
        }
        if let Some(parts) = template.parts {
            self.take_off_indentation(&parts);
        }
        let start = template.start;
        let form = if template.mixed { Form::Template(start) } else { Form::Plain(start) };
        Ok(Turn::Term(Read::new(form, template.from, self.at)))
    }

    /// Takes white space off the end of the piece of text that stands before a marker.
    fn trim_end(&mut self, template: &mut Template) {
        let from = template.last;
        self.raw.truncate(from + self.raw[from..].trim_end().len());
        let last = template.parts.as_mut().and_then(|parts| parts.last_mut());
        if let Some(part) = last.filter(|part| part.text && part.from == from) {
            part.to = self.raw.len();
        }
    }

    /// The end of an interpolation or a directive.
    pub(super) fn end_marker(&mut self, template: &mut Template) -> Step<()> {
        self.space()?;
        if self.peek() == b'~' {
            self.at += 1;
            template.trim = true;
        }
        self.expect(b'}')
    }
}

impl<'a> Template<'a> {
    pub fn new(
        from: usize,
        start: usize,
        marker: Option<&'a str>,
        write: bool,
        dedent: bool,
    ) -> Self {
        Self {
            from,
            start,
            marker,
            write,
            parts: (write && dedent).then(Vec::new),
            trim: false,
            last: 0,
            line_start: true,
            mixed: false,
            open: Vec::new(),
        }
    }

    pub fn part(&mut self, from: usize, to: usize) {
        if let Some(parts) = &mut self.parts {
            parts.push(Part { from, to, text: false });
        }
    }

    /// Text from here on was taken back; its parts have become empty.
    pub fn forget_after(&mut self, at: usize) {
        for part in self.parts.iter_mut().flatten().rev().take_while(|part| part.from >= at) {
            (part.from, part.to) = (at, at);
        }
    }
}
