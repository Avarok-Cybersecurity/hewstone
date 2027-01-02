//! `%{if}`, `%{for}` and what belongs to them.

use super::{
    template::Template,
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use crate::tree::{Id, Piece};
use alloc::{format, vec::Vec};

const FOR: &str = "Invalid 'for' directive";
/// In the order in which they are suggested.
const WORDS: [&str; 5] = ["if", "for", "else", "endif", "endfor"];

/// A directive of a template, from its `%{` to its `}`.
pub struct Marker {
    word: &'static str,
    span: Span,
}

/// A directive of which the word and the names have been read.
pub struct Directive {
    word: &'static str,
    from: usize,
    names: Names,
}

/// The names of a `for`.
type Names = (Option<Span>, Span);

impl Directive {
    pub fn has_expression(&self) -> bool {
        matches!(self.word, "if" | "for")
    }
}

impl<'a> Parser<'a> {
    /// A directive after its `%{`, up to where its expression begins.
    pub(super) fn directive(&mut self, open: Token) -> Result<Directive, Flow> {
        let (word, names) = self.directive_word()?;
        Ok(Directive { word, from: open.from, names })
    }

    pub(super) fn end_directive(
        &mut self,
        template: &mut Template<'a>,
        directive: Directive,
        mut flow: Flow,
        node: Id,
    ) {
        let next = self.peek();
        let word = directive.word;
        if flow == Flow::Go && next.kind != Kind::EndSequence {
            let summary = format!("Extra characters in {word} marker");
            flow = self.first_error(
                next.span(),
                summary,
                "Expected a closing brace to end the sequence, but found extra characters.",
            );
        }
        template.trim = self.text_of(next).starts_with('~');
        // After an error the marker goes up to where reading stopped.
        let span = (directive.from, next.to);
        self.skip_past(Kind::EndSequence);
        template.markers.push(Marker { word, span });
        let (key, value) = directive.names;
        template.pieces.push(match word {
            "if" => Piece::If(span, node),
            "for" => Piece::For(span, key, value, node),
            "else" => Piece::Else(span),
            _ => Piece::End(span),
        });
        if directive.has_expression() {
            self.go_down();
        } else if word != "else" && self.depth > template.depth {
            self.depth -= 1;
        }
        if self.recovering {
            template.leave(flow);
        }
    }

    /// The word of a directive, and the names of a `for`.
    fn directive_word(&mut self) -> Result<(&'static str, Names), Flow> {
        let token = self.peek();
        if token.kind != Kind::Name {
            return Err(self.first_error(token.span(), "Invalid template directive", "A template directive keyword (\"if\", \"for\", etc) is expected at the beginning of a %{ sequence."));
        }
        self.take();
        let text = self.text_of(token);
        let Some(word) = WORDS.into_iter().find(|word| *word == text) else {
            let meant = WORDS.into_iter().find(|word| distance(text, word) < 3);
            let meant =
                meant.map_or_else(Default::default, |word| format!(" Did you mean \"{word}\"?"));
            let detail = format!("\"{text}\" is not a valid template control keyword.{meant}");
            return Err(self.first_error(token.span(), "Invalid template control keyword", detail));
        };
        let names = if word == "for" { self.for_directive_names()? } else { Names::default() };
        Ok((word, names))
    }

    fn for_directive_names(&mut self) -> Result<Names, Flow> {
        let first = self.directive_name("For directive requires variable name after 'for'.")?;
        let mut names = (None, first);
        if self.accept(Kind::Comma).is_some() {
            let detail = "For directive requires value variable name after comma.";
            names = (Some(first), self.directive_name(detail)?);
        }
        let next = self.peek();
        if self.word("in") {
            return Ok(names);
        }
        let detail = "For directive requires 'in' keyword after names.";
        Err(self.first_error(next.span(), FOR, detail))
    }

    fn directive_name(&mut self, detail: &'static str) -> Result<Span, Flow> {
        let next = self.peek();
        match self.accept(Kind::Name) {
            Some(name) => Ok(name.span()),
            None => Err(self.first_error(next.span(), FOR, detail)),
        }
    }

    /// Whether every directive has its end, once the whole template was read.
    pub(super) fn check_markers(&mut self, markers: Vec<Marker>, end: Token) {
        /// An `if` or `for` that is open.
        struct Open {
            marker: Marker,
            in_else: bool,
        }
        let mut open: Vec<Open> = Vec::new();
        for marker in markers {
            let summary = format!("Unexpected {} directive", marker.word);
            let (word, span) = (marker.word, marker.span);
            if matches!(word, "if" | "for") {
                open.push(Open { marker, in_else: false });
                continue;
            }
            let Some(last) = open.last_mut() else {
                self.note(Diagnostic::new(
                    span,
                    summary,
                    "The control directives within this template are unbalanced.",
                ));
                continue;
            };
            let started = Some((last.marker.span, "."));
            let detail = match (word, last.marker.word) {
                ("else", "if") if !last.in_else => {
                    last.in_else = true;
                    continue;
                }
                ("else", "if") => "Already in the else clause for the if started at ",
                ("else", _) => {
                    self.note(Diagnostic::new(
                        span,
                        summary,
                        "An else clause is not expected for a for directive.",
                    ));
                    open.pop();
                    continue;
                }
                ("endfor", "if") => "Expecting an endif directive for the if started at ",
                ("endif", "for") => {
                    "Expecting an endfor directive corresponding to the for directive at "
                }
                _ => {
                    open.pop();
                    continue;
                }
            };
            self.note(Diagnostic { other: started, ..Diagnostic::new(span, summary, detail) });
            open.pop();
        }
        for Open { marker, .. } in open.into_iter().rev() {
            let (before, after) = match marker.word {
                "if" => ("The if directive at ", " is missing its corresponding endif directive."),
                _ => ("The for directive at ", " is missing its corresponding endfor directive."),
            };
            self.note(Diagnostic {
                other: Some((marker.span, after)),
                ..Diagnostic::new(end.span(), "Unexpected end of template", before)
            });
        }
    }
}

/// How many characters have to be added, removed or replaced to get from one word to the other.
fn distance(from: &str, to: &str) -> usize {
    // Far longer words are never near one of ours.
    if from.len() > 32 {
        return from.len();
    }
    let mut row: Vec<usize> = (0..=to.chars().count()).collect();
    for (line, a) in from.chars().enumerate() {
        let mut corner = core::mem::replace(&mut row[0], line + 1);
        for (column, b) in to.chars().enumerate() {
            let replaced = corner + usize::from(a != b);
            corner = row[column + 1];
            row[column + 1] = replaced.min(row[column] + 1).min(corner + 1);
        }
    }
    row.last().copied().unwrap_or(0)
}
