//! Expressions.

use super::{
    steps::{Frame, Turn},
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use crate::tree::{Id, Operator, Sign, NEGATE, NOT};

/// An expression that is being read.
pub struct Expression {
    /// How many messages there were before it, and before its current term.
    before: usize,
    term: usize,
    pub free: bool,
    /// Where its own entries begin on the stacks for signs and operators and for splats.
    waiting: usize,
    splats: usize,
    /// Whether the current term has to be left.
    flow: Flow,
    /// The `*` of a `.*` that is not ended by a bracket yet, and where the value before it ends.
    pub star: Option<(Token, usize)>,
    /// Where the value before the last dot ends.
    pub before_dot: usize,
}

/// Something in front of a value that waits for it.
pub enum Waiting {
    Sign(&'static Sign, Span),
    /// With its left side.
    Operator(&'static Operator, Id),
}

impl<'a> Parser<'a> {
    /// After a serious error, every other message ends the expression too.
    fn leave_if_new(&self, before: usize, flow: Flow) -> Flow {
        if self.recovering && self.found.len() > before {
            Flow::Leave
        } else {
            flow
        }
    }

    pub(super) fn begin(&mut self) -> Expression {
        let before = self.found.len();
        Expression {
            before,
            term: before,
            free: self.free,
            waiting: self.waiting.len(),
            splats: self.splats.len(),
            flow: Flow::Go,
            before_dot: 0,
            star: None,
        }
    }

    fn whole(&mut self, now: &Expression, flow: Flow, node: Id) -> Turn<'a> {
        self.waiting.truncate(now.waiting);
        self.splats.truncate(now.splats);
        Turn::Whole(self.leave_if_new(now.before, flow), node)
    }

    /// Signs and a value, or its beginning.
    pub(super) fn operand(&mut self, now: &mut Expression) -> Turn<'a> {
        loop {
            let token = self.peek();
            let sign = match token.kind {
                Kind::Minus => &NEGATE,
                Kind::Not => &NOT,
                _ => break,
            };
            self.take();
            self.waiting.push(Waiting::Sign(sign, token.span()));
        }
        (now.term, now.flow, now.star) = (self.found.len(), Flow::Go, None);
        self.value()
    }

    /// Everything that follows a value: members, elements, all members, and then an operator or a question mark.
    pub(super) fn after_value(
        &mut self,
        now: &mut Expression,
        flow: Flow,
        mut node: Id,
    ) -> Turn<'a> {
        let mut next = flow;
        loop {
            // A value or a member that is missing does not keep the next ones from being read.
            if next == Flow::Leave {
                now.flow = next;
            }
            next = match self.peek().kind {
                Kind::Dot => {
                    now.before_dot = self.value_end;
                    let dot = self.take();
                    self.member(now, dot, &mut node)
                }
                Kind::OpenBracket => {
                    let open = self.take();
                    if now.star.take().is_some() {
                        node = self.close_splat(node);
                    }
                    // Around the star line ends count as they do around the brackets.
                    if self.accept(Kind::Star).is_none() {
                        self.free = true;
                        return Turn::Ask(Frame::Element(node, open));
                    }
                    self.end_of_star(open, &mut node)
                }
                _ => break,
            };
        }
        while self.splats.len() > now.splats {
            node = self.close_splat(node);
        }
        let flow = self.leave_if_new(now.term, now.flow);
        if flow == Flow::Leave {
            return self.whole(now, flow, node);
        }
        let token = self.peek();
        if matches!(token.kind, Kind::Operator | Kind::Star | Kind::Minus) {
            self.take();
            if let Some(operator) = Operator::of(self.text_of(token)) {
                let left = self.bind(now, node, operator.level);
                self.waiting.push(Waiting::Operator(operator, left));
            }
            return self.operand(now);
        }
        let node = self.bind(now, node, 0);
        let end = self.value_end;
        if self.accept(Kind::Question).is_some() {
            return Turn::Ask(Frame::Branch(node, end, None));
        }
        self.whole(now, Flow::Go, node)
    }

    /// Puts a value together with what waits for it and binds at least as tight as this.
    fn bind(&mut self, now: &Expression, mut node: Id, level: u8) -> Id {
        while self.waiting.len() > now.waiting {
            node = match self.waiting.last() {
                Some(Waiting::Sign(sign, at)) => self.nodes.sign(sign, *at, node),
                Some(Waiting::Operator(operator, left)) if operator.level >= level => {
                    self.nodes.operation(operator, *left, node)
                }
                _ => break,
            };
            self.waiting.pop();
        }
        node
    }

    pub(super) fn after_branch(
        &mut self,
        (condition, end, yes): (Id, usize, Option<Id>),
        flow: Flow,
        node: Id,
        now: &Expression,
    ) -> Turn<'a> {
        if let Some(yes) = yes {
            let node = self.nodes.conditional(condition, yes, node);
            return self.whole(now, flow, node);
        }
        if flow == Flow::Leave {
            return self.whole(now, flow, node);
        }
        if self.accept(Kind::Colon).is_some() {
            return Turn::Ask(Frame::Branch(condition, end, Some(node)));
        }
        let next = self.peek();
        self.note(Diagnostic::new(next.span(), "Missing false expression in conditional", "The conditional operator (...?...:...) requires a false expression, delimited by a colon."));
        // Only the condition is left of it.
        self.value_end = end;
        self.whole(now, Flow::Go, condition)
    }
}
