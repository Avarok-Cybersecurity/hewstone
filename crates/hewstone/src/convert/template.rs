//! What strings and heredocs have in common: text with interpolations and directives.

use super::{expression::Want, heredoc::Part, Converter, Step, Stop};

/// A template that is being read.
pub struct Template<'n> {
    /// The end marker of a heredoc; a string has none.
    pub marker: Option<&'n str>,
    /// Whether its text is wanted.
    pub write: bool,
    /// The parts one after the other, for heredocs whose indentation is taken off.
    pub parts: Option<alloc::vec::Vec<Part>>,
    /// The last marker ended with `~`, so the next piece of text loses the white space at its start.
    pub trim: bool,
    /// Where the last piece of text begins in `raw`.
    pub last: usize,
    /// The next character begins a line of the heredoc.
    pub line_start: bool,
    /// There is something besides text.
    pub mixed: bool,
}

/// What ended a sequence of parts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Template,
    Else,
    EndIf,
    EndFor,
}

impl Converter<'_> {
    /// Reads parts up to the end of the template or a directive that does not open anything.
    pub(super) fn parts(&mut self, template: &mut Template) -> Step<End> {
        loop {
            let found = if template.marker.is_some() {
                self.lines(template)?
            } else {
                self.piece(template)?
            };
            if found {
                return Ok(End::Template);
            }
            // Here stands `${` or `%{`.
            let directive = self.peek() == b'%';
            template.mixed = true;
            template.trim = false;
            template.line_start = false;
            self.at += 2;
            if self.peek() == b'~' {
                self.at += 1;
                self.trim_end(template);
            }
            if directive {
                if let Some(end) = self.deeper(|converter| converter.directive(template))? {
                    return Ok(end);
                }
            } else {
                let from = self.raw.len();
                let want = if template.write { Want::Text } else { Want::Nothing };
                self.with_lines(true, |converter| converter.expression(want))?;
                self.end_marker(template)?;
                template.part(from, self.raw.len());
            }
        }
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
    fn end_marker(&mut self, template: &mut Template) -> Step<()> {
        self.with_lines(true, Self::space)?;
        if self.peek() == b'~' {
            self.at += 1;
            template.trim = true;
        }
        self.expect(b'}')
    }

    /// A directive after its `%{`. One that ends a sequence is returned.
    fn directive(&mut self, template: &mut Template) -> Step<Option<End>> {
        self.with_lines(true, Self::space)?;
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        let end = match &self.source[from..to] {
            b"if" => return self.if_directive(template).map(|()| None),
            b"for" => {
                self.at = from;
                return self.for_directive(template).map(|()| None);
            }
            b"else" => End::Else,
            b"endif" => End::EndIf,
            b"endfor" => End::EndFor,
            _ => return Err(Stop::Invalid),
        };
        self.end_marker(template)?;
        Ok(Some(end))
    }

    fn if_directive(&mut self, template: &mut Template) -> Step<()> {
        let condition = self.with_lines(true, |converter| converter.expression(Want::Nothing))?;
        self.end_marker(template)?;
        self.push_marker(template, &["if ", &self.text[condition.from..condition.to]]);
        match self.parts(template)? {
            End::EndIf => {}
            End::Else => {
                let marker = self.raw.len();
                self.push_marker(template, &["else"]);
                let text = self.raw.len();
                if self.parts(template)? != End::EndIf {
                    return Err(Stop::Invalid);
                }
                if self.raw.len() == text {
                    self.raw.truncate(marker);
                    template.forget_after(marker);
                }
            }
            _ => return Err(Stop::Invalid),
        }
        self.push_marker(template, &["endif"]);
        Ok(())
    }

    fn for_directive(&mut self, template: &mut Template) -> Step<()> {
        let (names, collection) = self.with_lines(true, |converter| {
            let names = converter.for_names()?;
            Ok((names, converter.expression(Want::Nothing)?))
        })?;
        self.end_marker(template)?;
        let (first, second) = names;
        let text = self.text;
        let (comma, second) = second.map_or(("", ""), |(from, to)| (", ", &text[from..to]));
        let collection = &text[collection.from..collection.to];
        self.push_marker(
            template,
            &["for ", &text[first.0..first.1], comma, second, " in ", collection],
        );
        if self.parts(template)? != End::EndFor {
            return Err(Stop::Invalid);
        }
        self.push_marker(template, &["endfor"]);
        Ok(())
    }

    fn push_marker(&mut self, template: &mut Template, words: &[&str]) {
        if template.write {
            let from = self.raw.len();
            self.raw.push_str("%{");
            words.iter().for_each(|word| self.raw.push_str(word));
            self.raw.push('}');
            template.part(from, self.raw.len());
        }
    }
}

impl<'n> Template<'n> {
    pub fn new(marker: Option<&'n str>, write: bool, dedent: bool) -> Self {
        let parts = (write && dedent).then(alloc::vec::Vec::new);
        Self { marker, write, parts, trim: false, last: 0, line_start: true, mixed: false }
    }

    fn part(&mut self, from: usize, to: usize) {
        if let Some(parts) = &mut self.parts {
            parts.push(Part { from, to, text: false });
        }
    }

    /// Text from here on was taken back; its parts have become empty.
    fn forget_after(&mut self, at: usize) {
        for part in self.parts.iter_mut().flatten().rev().take_while(|part| part.from >= at) {
            (part.from, part.to) = (at, at);
        }
    }
}
