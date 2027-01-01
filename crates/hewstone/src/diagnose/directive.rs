//! `%{if}`, `%{for}` and what belongs to them.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use alloc::{format, vec::Vec};

const FOR: &str = "Invalid 'for' directive";
/// In the order in which they are suggested.
const WORDS: [&str; 5] = ["if", "for", "else", "endif", "endfor"];

/// A directive of a template, from its `%{` to its `}`.
pub struct Marker {
    word: &'static str,
    span: Span,
}

impl Parser<'_> {
    /// A directive after its `%{`.
    pub(super) fn directive(&mut self, open: Token, markers: &mut Vec<Marker>) -> Flow {
        let word = self.with_lines(true, Self::directive_word);
        let word = match word {
            Ok(word) => word,
            Err(flow) => {
                self.skip_past(Kind::EndSequence);
                return flow;
            }
        };
        let mut flow = self.with_lines(true, |parser| {
            let flow = match word {
                "if" | "for" => parser.expression(),
                _ => Flow::Go,
            };
            let next = parser.peek();
            if flow == Flow::Leave || next.kind == Kind::EndSequence {
                return flow;
            }
            let summary = format!("Extra characters in {word} marker");
            let _ = parser.first_error(
                next.span(),
                summary,
                "Expected a closing brace to end the sequence, but found extra characters.",
            );
            Flow::Leave
        });
        // After an error the marker goes up to where reading stopped.
        let end = self.with_lines(true, Self::peek).to;
        self.skip_past(Kind::EndSequence);
        markers.push(Marker { word, span: (open.from, end) });
        if !self.recovering {
            flow = Flow::Go;
        }
        flow
    }

    /// The word of a directive, and the names of a `for`.
    fn directive_word(&mut self) -> Result<&'static str, Flow> {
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
        if word == "for" {
            self.for_directive_names()?;
        }
        Ok(word)
    }

    fn for_directive_names(&mut self) -> Result<(), Flow> {
        let next = self.peek();
        if self.accept(Kind::Name).is_none() {
            return Err(self.first_error(
                next.span(),
                FOR,
                "For directive requires variable name after 'for'.",
            ));
        }
        if self.accept(Kind::Comma).is_some() {
            let next = self.peek();
            if self.accept(Kind::Name).is_none() {
                return Err(self.first_error(
                    next.span(),
                    FOR,
                    "For directive requires value variable name after comma.",
                ));
            }
        }
        let next = self.peek();
        if !self.word("in") {
            return Err(self.first_error(
                next.span(),
                FOR,
                "For directive requires 'in' keyword after names.",
            ));
        }
        Ok(())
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
