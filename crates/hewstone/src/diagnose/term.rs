//! What follows a value: members and elements.

use super::{
    expression::Expression,
    steps::Turn,
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use crate::tree::{Id, Kind as NodeKind, Segment, Step};
use alloc::{format, vec::Vec};

const INDEX: &str = "Invalid legacy index syntax";

impl<'a> Parser<'a> {
    /// A member after its dot.
    pub(super) fn member(&mut self, now: &mut Expression, dot: Token, node: &mut Id) -> Flow {
        let next = self.peek();
        let text = self.text_of(next);
        let span = (dot.from, next.to);
        match (next.kind, now.star) {
            (Kind::Name, _) => {
                self.take();
                let segment = Segment::Name(next.span());
                *node = self.nodes.step(*node, Step { span, segment });
            }
            (Kind::Number, star) => {
                self.take();
                if let Some((first, second)) = text.split_once('.') {
                    let (place, how) = match star {
                        Some((star, _)) => (star.span(), " with a full splat expression [*]"),
                        None => (next.span(), ""),
                    };
                    self.note(Diagnostic::new(place, INDEX, format!("When using the legacy index syntax, chaining two indexes together is not permitted. Use the proper index syntax{how} instead, like [{first}][{second}].")));
                } else {
                    self.check_number(next);
                    let segment = Segment::Number(next.span());
                    *node = self.nodes.step(*node, Step { span, segment });
                }
            }
            (Kind::Star, None) => {
                now.star = Some((self.take(), now.before_dot));
                self.open_splat(span, false, node);
            }
            (Kind::Star, Some(_)) => {
                return self.first_error(next.span(), "Nested splat expression not allowed", "A splat expression (*) cannot be used inside another attribute-only splat expression.");
            }
            _ => {
                let (summary, detail) =
                    ("Invalid attribute name", "An attribute name is required after a dot.");
                return match now.star.take() {
                    Some((star, end)) => {
                        // Only what stands before the star is left.
                        self.value_end = end;
                        self.first_error(star.span(), summary, detail)
                    }
                    None => self.error(next.span(), summary, detail),
                };
            }
        }
        Flow::Go
    }

    /// From here on everything belongs to each item.
    fn open_splat(&mut self, marker: Span, full: bool, node: &mut Id) {
        self.splats.push((*node, marker));
        *node = self.nodes.add(NodeKind::Item { full }, marker, marker, Vec::new());
    }

    pub(super) fn close_splat(&mut self, each: Id) -> Id {
        match self.splats.pop() {
            Some((source, marker)) => self.nodes.splat(source, marker, each),
            None => each,
        }
    }

    /// The bracket after `[*`.
    pub(super) fn end_of_star(&mut self, open: Token, node: &mut Id) -> Flow {
        if let Some(close) = self.accept(Kind::CloseBracket) {
            self.open_splat((open.from, close.to), true, node);
            return Flow::Go;
        }
        if self.recovering {
            self.value_end = self.take().to;
            return Flow::Go;
        }
        self.take();
        let place = self.skip_past(Kind::CloseBracket).span();
        self.first_error(place, "Missing close bracket on splat index", "The star for a full splat operator must be immediately followed by a closing bracket (\"]\").")
    }

    /// What follows the expression in the brackets after a value.
    pub(super) fn after_element(&mut self, of: Id, open: Token, flow: Flow, key: Id) -> Turn<'a> {
        if flow == Flow::Leave {
            self.skip_past(Kind::CloseBracket);
            return Turn::LEAVE;
        }
        if let Some(close) = self.accept(Kind::CloseBracket) {
            let span = (open.from, close.to);
            return Turn::Value(Flow::Go, self.nodes.element(of, key, open.span(), span));
        }
        if self.recovering {
            self.value_end = self.take().to;
            return Turn::Value(Flow::Go, of);
        }
        let place = self.skip_past(Kind::CloseBracket).span();
        let flow = self.first_error(
            place,
            "Missing close bracket on index",
            "The index operator must end with a closing bracket (\"]\").",
        );
        Turn::Value(flow, of)
    }
}
