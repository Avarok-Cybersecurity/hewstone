//! `for` expressions.

use super::{
    steps::{Frame, Turn},
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use crate::tree::{self, Id, Kind as NodeKind, NO_NODE};
use alloc::{boxed::Box, vec::Vec};

const FOR: &str = "Invalid 'for' expression";

/// A `for` in brackets that is being read.
pub struct For {
    open: Token,
    close: Kind,
    key: Option<Span>,
    value: Span,
    /// The expressions that were read, and what comes next.
    parts: Vec<Id>,
    stage: Stage,
    /// The key was wrong.
    wrong: bool,
    /// Where the key is, or the value if there is none.
    first: Span,
    with_key: bool,
    group: Option<Token>,
}

#[derive(Clone, Copy)]
enum Stage {
    Collection,
    First,
    Value,
    Condition,
}

impl<'a> Parser<'a> {
    /// After the word `for`, up to and with the closing token.
    pub(super) fn for_expression(&mut self, open: Token, close: Kind) -> Turn<'a> {
        let (key, value) = match self.for_names(close) {
            Ok(names) => names,
            Err(flow) => return self.leave_for(flow, close),
        };
        Turn::Ask(Frame::For(For {
            open,
            close,
            key,
            value,
            parts: Vec::new(),
            stage: Stage::Collection,
            wrong: false,
            first: (0, 0),
            with_key: false,
            group: None,
        }))
    }

    /// The names of a `for` with the `in` after them.
    fn for_names(&mut self, close: Kind) -> Result<(Option<Span>, Span), Flow> {
        let Some(first) = self.accept(Kind::Name) else {
            let detail = "For expression requires variable name after 'for'.";
            return Err(self.for_error(detail, close));
        };
        let mut names = (None, first.span());
        if self.accept(Kind::Comma).is_some() {
            let Some(second) = self.accept(Kind::Name) else {
                let detail = "For expression requires value variable name after comma.";
                return Err(self.for_error(detail, close));
            };
            names = (Some(first.span()), second.span());
        }
        if !self.word("in") {
            let detail = "For expression requires the 'in' keyword after its name declarations.";
            return Err(self.for_error(detail, close));
        }
        Ok(names)
    }

    fn leave_for(&mut self, flow: Flow, close: Kind) -> Turn<'a> {
        if flow == Flow::Leave {
            self.skip_past(close);
        }
        Turn::Value(flow, NO_NODE)
    }

    pub(super) fn after_for_part(&mut self, mut part: For, flow: Flow, node: Id) -> Turn<'a> {
        let close = part.close;
        part.parts.push(node);
        match part.stage {
            Stage::Collection => {
                if flow == Flow::Leave {
                    return self.leave_for(flow, close);
                }
                if self.accept(Kind::Colon).is_none() {
                    let flow = self.for_error(
                        "For expression requires a colon after the collection expression.",
                        close,
                    );
                    return self.leave_for(flow, close);
                }
                part.stage = Stage::First;
                part.first.0 = self.peek().from;
                return Turn::Ask(Frame::For(part));
            }
            Stage::First => {
                part.wrong = flow == Flow::Leave;
                part.first.1 = self.value_end;
                // A value is read even if its key was wrong.
                if self.accept(Kind::Arrow).is_some() {
                    part.with_key = true;
                    part.stage = Stage::Value;
                    return Turn::Ask(Frame::For(part));
                }
            }
            Stage::Value | Stage::Condition => {}
        }
        if flow == Flow::Leave || part.wrong {
            return self.leave_for(Flow::Leave, close);
        }
        if !matches!(part.stage, Stage::Condition) {
            part.group = self.accept(Kind::Ellipsis);
            if self.word("if") {
                part.stage = Stage::Condition;
                return Turn::Ask(Frame::For(part));
            }
        }
        self.end_for(part)
    }

    fn end_for(&mut self, part: For) -> Turn<'a> {
        let close = part.close;
        let end = self.accept(close);
        let flow = if end.is_some() {
            Flow::Go
        } else {
            self.for_error("Extra characters after the end of the 'for' expression.", close)
        };
        let object = close == Kind::CloseBrace;
        if object != part.with_key {
            self.note(Diagnostic::new(
                part.first,
                FOR,
                if object {
                    "Key expression is required when building an object."
                } else {
                    "Key expression is not valid when building a tuple."
                },
            ));
        }
        if let (false, Some(group)) = (object, part.group) {
            self.note(Diagnostic::new(
                group.span(),
                FOR,
                "Grouping ellipsis (...) cannot be used when building a tuple.",
            ));
        }
        let Some(end) = end else { return self.leave_for(flow, close) };
        let parts = tree::For {
            open: part.open.span(),
            close: end.span(),
            key: part.key,
            value: part.value,
            grouped: part.group.is_some(),
            with_key: part.with_key,
            with_condition: matches!(part.stage, Stage::Condition),
        };
        let span = (part.open.from, end.to);
        let kind = NodeKind::For(Box::new(parts));
        Turn::Value(Flow::Go, self.nodes.add(kind, span, part.open.span(), part.parts))
    }

    fn for_error(&mut self, detail: &'static str, close: Kind) -> Flow {
        let next = self.peek();
        let flow = self.first_error(next.span(), FOR, detail);
        if flow == Flow::Go {
            self.skip_past(close);
        }
        flow
    }
}
