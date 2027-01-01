//! Making nodes from what was read.

use super::{Id, Kind, Node, Nodes, Operator, Segment, Sign, Step, NO_NODE};
use crate::diagnose::Span;
use alloc::{vec, vec::Vec};

impl Nodes {
    pub fn new() -> Self {
        let nothing = Node {
            kind: Kind::Literal("dynamic"),
            span: (0, 0),
            range: (0, 0),
            children: Vec::new(),
        };
        Self(vec![nothing])
    }

    /// Forgets what belongs to an expression that is done.
    pub fn clear(&mut self) {
        self.0.truncate(NO_NODE + 1);
    }

    pub fn span(&self, id: Id) -> Span {
        self.0[id].span
    }

    pub fn range(&self, id: Id) -> Span {
        self.0[id].range
    }

    pub fn add(&mut self, kind: Kind, span: Span, range: Span, children: Vec<Id>) -> Id {
        self.0.push(Node { kind, span, range, children });
        self.0.len() - 1
    }

    pub fn literal(&mut self, kind: &'static str, span: Span) -> Id {
        self.add(Kind::Literal(kind), span, span, Vec::new())
    }

    /// A name that stands alone, or one of the three words.
    pub fn name(&mut self, text: &str, span: Span) -> Id {
        match text {
            "true" | "false" => self.literal("bool", span),
            "null" => self.literal("dynamic", span),
            _ => {
                let step = Step { span, segment: Segment::Name(span) };
                self.add(Kind::Names(vec![step]), span, span, Vec::new())
            }
        }
    }

    /// Adds a fixed step.
    pub fn step(&mut self, of: Id, step: Step) -> Id {
        let end = step.span.1;
        let node = &mut self.0[of];
        if let Kind::Names(steps) | Kind::Steps(steps) = &mut node.kind {
            steps.push(step);
            node.span.1 = end;
            node.range.1 = end;
            return of;
        }
        let begins_here = matches!(node.kind, Kind::Item { full: false });
        let span = (if begins_here { step.span.0 } else { node.span.0 }, end);
        self.add(Kind::Steps(vec![step]), span, span, vec![of])
    }

    /// An element, which is a step if its key is a literal. `span` is that of the brackets.
    pub fn element(&mut self, of: Id, key: Id, open: Span, span: Span) -> Id {
        let node = &self.0[key];
        let segment = match (&node.kind, node.children.as_slice()) {
            (Kind::Literal("number"), _) => Segment::Number(node.span),
            (Kind::Literal(_), _) => Segment::Nothing,
            (Kind::Template, [only]) if matches!(self.0[*only].kind, Kind::Literal(_)) => {
                Segment::Text(node.span)
            }
            _ => {
                let span = (self.span(of).0, span.1);
                return self.add(Kind::Index, span, open, vec![of, key]);
            }
        };
        self.step(of, Step { span, segment })
    }

    pub fn splat(&mut self, of: Id, marker: Span, each: Id) -> Id {
        let span = (self.span(of).0, self.span(each).1);
        self.add(Kind::Splat(marker), span, marker, vec![of, each])
    }

    pub fn sign(&mut self, sign: &'static Sign, at: Span, operand: Id) -> Id {
        let span = (at.0, self.span(operand).1);
        self.add(Kind::Sign(sign), span, at, vec![operand])
    }

    pub fn operation(&mut self, operator: &'static Operator, left: Id, right: Id) -> Id {
        let span = (self.span(left).0, self.span(right).1);
        self.add(Kind::Operation(operator), span, self.range(left), vec![left, right])
    }

    pub fn conditional(&mut self, condition: Id, yes: Id, no: Id) -> Id {
        let span = (self.span(condition).0, self.span(no).1);
        self.add(Kind::Conditional, span, self.range(condition), vec![condition, yes, no])
    }

    /// Parentheses around a node.
    pub fn group(&mut self, span: Span, inner: Id) -> Id {
        self.add(Kind::Group, span, self.range(inner), vec![inner])
    }

    /// The key of an object. One that is a single word has nothing inside it.
    pub fn key(&mut self, key: Id) -> Id {
        let node = &self.0[key];
        let word = match &node.kind {
            Kind::Names(steps) => steps.len() == 1,
            Kind::Literal(kind) => *kind != "number",
            _ => false,
        };
        let inner = if word { Vec::new() } else { vec![key] };
        self.add(Kind::Group, node.span, node.range, inner)
    }
}
