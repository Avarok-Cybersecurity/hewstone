//! Expressions inside expressions, without calls inside calls: what is open lies on a stack of its own.

use super::{
    call::Arguments,
    collection::{Array, Object},
    expression::Expression,
    loops::For,
    template::Template,
    token::Token,
    Flow, Parser,
};
use crate::{
    tree::{Id, NO_NODE},
    MAX_DEPTH,
};

/// Something that is open and waits for the expression inside it.
pub enum Frame<'a> {
    /// A conditional: its condition, where that ends, and then also its first result.
    Branch(Id, usize, Option<Id>),
    /// A value in front of the opening bracket.
    Element(Id, Token),
    /// The opening sign, and how many messages there were.
    Parentheses(Token, usize),
    Array(Array),
    Object(Object),
    For(For),
    Call(Arguments),
    Template(Template<'a>),
}

/// What follows from a step.
pub enum Turn<'a> {
    /// An expression is needed for this.
    Ask(Frame<'a>),
    /// A value was read, without what may follow it.
    Value(Flow, Id),
    /// The expression is over.
    Whole(Flow, Id),
}

impl Turn<'_> {
    /// Something has to be left, so it has no node.
    pub const LEAVE: Self = Self::Value(Flow::Leave, NO_NODE);
}

impl<'a> Parser<'a> {
    pub(super) fn expression(&mut self) -> (Flow, Id) {
        let mut now = self.begin();
        let mut turn = self.operand(&mut now);
        loop {
            turn = match turn {
                Turn::Ask(frame) => {
                    if !matches!(frame, Frame::Branch(..)) && !self.go_down() {
                        self.frames.clear();
                        return (Flow::Leave, NO_NODE);
                    }
                    self.frames.push((frame, now));
                    now = self.begin();
                    self.operand(&mut now)
                }
                Turn::Value(flow, node) => {
                    self.free = now.free;
                    self.after_value(&mut now, flow, node)
                }
                Turn::Whole(flow, node) => {
                    let Some((frame, outer)) = self.frames.pop() else { return (flow, node) };
                    now = outer;
                    self.depth -= usize::from(!matches!(frame, Frame::Branch(..)));
                    self.resume(frame, flow, node, &now)
                }
            };
        }
    }

    /// Gives an expression to what waits for it.
    fn resume(&mut self, frame: Frame<'a>, flow: Flow, node: Id, now: &Expression) -> Turn<'a> {
        match frame {
            Frame::Branch(condition, end, yes) => {
                self.after_branch((condition, end, yes), flow, node, now)
            }
            Frame::Element(of, open) => self.after_element(of, open, flow, node),
            Frame::Parentheses(open, before) => self.after_group(open, before, flow, node),
            Frame::Array(array) => self.after_item(array, flow, node),
            Frame::Object(object) => self.after_object_part(object, flow, node),
            Frame::For(part) => self.after_for_part(part, flow, node),
            Frame::Call(call) => self.after_argument(call, flow, node),
            Frame::Template(template) => self.after_sequence(template, flow, node),
        }
    }

    /// Goes one level down. Too deep, the rest of the text is left.
    pub(super) fn go_down(&mut self) -> bool {
        if self.depth == MAX_DEPTH {
            self.deep.get_or_insert(self.tokens[self.at].from);
            self.at = self.tokens.len() - 1;
        }
        if self.deep.is_some() {
            return false;
        }
        self.depth += 1;
        true
    }
}
