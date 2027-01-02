//! Strings and heredocs.

use super::{
    directive::{Directive, Marker},
    steps::{Frame, Turn},
    token::{Kind, Token},
    Flow, Parser,
};
use crate::{
    convert::heredoc::indentation,
    tree::{build_template, Id, Piece, NO_NODE},
};
use alloc::{format, vec::Vec};

const EXTRA: &str = "Expected a closing brace to end the interpolation expression, but found extra characters.\n\nThis can happen when you include interpolation syntax for another language, such as shell scripting, but forget to escape the interpolation start token. If this is an embedded sequence for another language, escape it by starting with \"$${\" instead of just \"${\".";
const EXTRA_COLON: &str = "Template interpolation doesn't expect a colon at this location. Did you intend this to be a literal sequence to be processed as part of another language? If so, you can escape it by starting with \"$${\" instead of just \"${\".";

/// A template that is being read.
pub struct Template<'a> {
    open: Token,
    /// Its first token inside.
    first: Token,
    pub markers: Vec<Marker>,
    pub pieces: Vec<Piece>,
    /// The lines of a heredoc whose indentation is taken off, each with whether it is text.
    lines: Option<Vec<(bool, &'a str)>>,
    /// The last marker ended with `~`, so the next text loses the white space at its start.
    pub trim: bool,
    flow: Flow,
    /// The level it stands on.
    pub depth: usize,
    /// What the expression belongs to that is read now: an interpolation or a directive.
    sequence: Option<Directive>,
}

impl<'a> Parser<'a> {
    /// A template after its opening token.
    pub(super) fn template(&mut self, open: Token) -> Turn<'a> {
        let flush = self.text_of(open).starts_with("<<-");
        self.template_parts(Template {
            open,
            first: self.tokens[self.at],
            markers: Vec::new(),
            pieces: Vec::new(),
            lines: flush.then(Vec::new),
            trim: false,
            flow: Flow::Go,
            depth: self.depth,
            sequence: None,
        })
    }

    /// Reads parts up to the next expression or the end of the template.
    fn template_parts(&mut self, mut template: Template<'a>) -> Turn<'a> {
        loop {
            self.free = false;
            let token = self.take();
            let text = self.text_of(token);
            match token.kind {
                Kind::Plain => template.text(token, text),
                Kind::Quoted => {
                    self.escapes(token);
                    template.text(token, text);
                }
                Kind::Interpolation => {
                    template.begin_marker(text);
                    self.free = true;
                    return Turn::Ask(Frame::Template(template));
                }
                Kind::Directive => {
                    template.begin_marker(text);
                    self.free = true;
                    match self.directive(token) {
                        Ok(directive) if directive.has_expression() => {
                            template.sequence = Some(directive);
                            return Turn::Ask(Frame::Template(template));
                        }
                        Ok(directive) => {
                            self.end_directive(&mut template, directive, Flow::Go, NO_NODE);
                        }
                        Err(flow) => {
                            self.skip_past(Kind::EndSequence);
                            template.leave(flow);
                        }
                    }
                }
                Kind::CloseQuote | Kind::CloseHeredoc => {
                    return self.end_template(template, token);
                }
                _ => {
                    let part = self.first_error(
                        token.span(),
                        "Unterminated template string",
                        "No closing marker was found for the string.",
                    );
                    template.leave(part);
                    let close = if template.open.kind == Kind::OpenQuote {
                        Kind::CloseQuote
                    } else {
                        Kind::CloseHeredoc
                    };
                    let end = self.skip_past(close);
                    return self.end_template(template, end);
                }
            }
        }
    }

    /// Goes on after the expression of an interpolation or a directive.
    pub(super) fn after_sequence(
        &mut self,
        mut template: Template<'a>,
        flow: Flow,
        node: Id,
    ) -> Turn<'a> {
        if let Some(directive) = template.sequence.take() {
            self.end_directive(&mut template, directive, flow, node);
        } else {
            self.end_interpolation(&mut template, flow, node);
        }
        self.template_parts(template)
    }

    fn end_template(&mut self, mut template: Template<'a>, end: Token) -> Turn<'a> {
        self.depth = template.depth;
        if self.deep.is_none() {
            self.check_markers(template.markers, end);
        }
        // With an error there is no tree, and then the directives may lack their ends.
        if !self.found.is_empty() {
            return Turn::Value(template.flow, NO_NODE);
        }
        if let (Some(lines), Some(Piece::Text(span))) =
            (template.lines, template.pieces.first_mut())
        {
            span.0 += self.first_indentation(&lines);
        }
        let quoted = template.open.kind == Kind::OpenQuote;
        let span = (template.open.from, end.to);
        let node = build_template(&mut self.nodes, template.pieces, span, quoted);
        Turn::Value(template.flow, node)
    }

    /// How many bytes the first line of a heredoc loses.
    fn first_indentation(&self, lines: &[(bool, &str)]) -> usize {
        let mut first = None;
        let common = indentation(lines.iter().copied(), |loses| {
            first.get_or_insert(loses);
        });
        match (first, lines) {
            (Some(true), [(_, text), ..]) => self.unicode.visible_length(text, common),
            _ => 0,
        }
    }

    fn end_interpolation(&mut self, template: &mut Template<'a>, mut flow: Flow, node: Id) {
        if flow == Flow::Go {
            let next = self.peek();
            let where_to = match next.kind {
                Kind::EndSequence => {
                    self.take();
                    template.trim = self.text_of(next).starts_with('~');
                    return template.pieces.push(Piece::Value(node));
                }
                // The quote that was meant to end the string.
                Kind::OpenQuote if template.open.kind == Kind::OpenQuote => "the quoted template",
                Kind::End => "the file",
                _ => "",
            };
            flow = if where_to.is_empty() {
                let detail = if next.kind == Kind::Colon { EXTRA_COLON } else { EXTRA };
                self.first_error(
                    next.span(),
                    "Extra characters after interpolation expression",
                    detail,
                )
            } else {
                self.first_error(template.first.span(), "Unclosed template interpolation sequence", format!("There is no closing brace for this interpolation sequence before the end of {where_to}. This might be caused by incorrect nesting inside the given expression."))
            };
        }
        self.skip_past(Kind::EndSequence);
        template.leave(flow);
    }
}

impl<'a> Template<'a> {
    /// Remembers that the template is to be left after it was read.
    pub fn leave(&mut self, flow: Flow) {
        if flow == Flow::Leave {
            self.flow = flow;
        }
    }

    fn text(&mut self, token: Token, mut text: &'a str) {
        if core::mem::take(&mut self.trim) {
            text = text.trim_start();
        }
        if let Some(lines) = &mut self.lines {
            lines.push((true, text));
        }
        match self.pieces.last_mut() {
            Some(Piece::Text(span)) => span.1 = token.to,
            _ => self.pieces.push(Piece::Text((token.from, token.to))),
        }
    }

    /// Before `${` or `%{`.
    fn begin_marker(&mut self, marker: &str) {
        self.trim = false;
        let Some(lines) = &mut self.lines else { return };
        if let (Some((true, text)), true) = (lines.last_mut(), marker.ends_with('~')) {
            *text = text.trim_end();
        }
        lines.push((false, ""));
    }
}
