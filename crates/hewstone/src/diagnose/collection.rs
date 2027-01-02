//! Arrays and objects.

use super::{
    steps::{Frame, Turn},
    token::{Kind, Token},
    Flow, Parser,
};
use crate::tree::{Id, Kind as NodeKind, NO_NODE};
use alloc::vec::Vec;

const SEPARATOR: &str = "Missing key/value separator";

/// An array that is being read.
pub struct Array {
    open: Token,
    items: Vec<Id>,
}

/// An object that is being read, with its keys and values in turn.
pub struct Object {
    open: Token,
    items: Vec<Id>,
}

impl<'a> Parser<'a> {
    /// A message that stands for the whole construct, which is left.
    fn no_collection(
        &mut self,
        token: Token,
        summary: &'static str,
        detail: &'static str,
    ) -> Turn<'a> {
        Turn::Value(self.first_error(token.span(), summary, detail), NO_NODE)
    }

    pub(super) fn array(&mut self, open: Token) -> Turn<'a> {
        self.free = true;
        if self.word("for") {
            return self.for_expression(open, Kind::CloseBracket);
        }
        self.next_item(Array { open, items: Vec::new() })
    }

    fn next_item(&mut self, array: Array) -> Turn<'a> {
        let Some(close) = self.accept(Kind::CloseBracket) else {
            return Turn::Ask(Frame::Array(array));
        };
        let Array { open, items } = array;
        let node = self.nodes.add(NodeKind::Tuple, (open.from, close.to), open.span(), items);
        Turn::Value(Flow::Go, node)
    }

    pub(super) fn after_item(&mut self, mut array: Array, flow: Flow, node: Id) -> Turn<'a> {
        if flow == Flow::Leave {
            self.skip_past(Kind::CloseBracket);
            return Turn::LEAVE;
        }
        array.items.push(node);
        let next = self.peek();
        let turn = match next.kind {
            Kind::Comma => {
                self.take();
                return self.next_item(array);
            }
            Kind::CloseBracket => return self.next_item(array),
            Kind::End => self.no_collection(array.open, "Unterminated tuple constructor expression", "There is no corresponding closing bracket before the end of the file. This may be caused by incorrect bracket nesting elsewhere in this file."),
            _ => self.no_collection(
                next,
                "Missing item separator",
                "Expected a comma to mark the beginning of the next item.",
            ),
        };
        self.skip_past(Kind::CloseBracket);
        turn
    }

    pub(super) fn object(&mut self, open: Token) -> Turn<'a> {
        self.free = true;
        if self.word("for") {
            return self.for_expression(open, Kind::CloseBrace);
        }
        self.next_key(Object { open, items: Vec::new() })
    }

    fn next_key(&mut self, object: Object) -> Turn<'a> {
        self.free = false;
        while self.accept(Kind::Newline).is_some() {}
        let Some(close) = self.accept(Kind::CloseBrace) else {
            return Turn::Ask(Frame::Object(object));
        };
        let Object { open, items } = object;
        let node = self.nodes.add(NodeKind::Object, (open.from, close.to), open.span(), items);
        Turn::Value(Flow::Go, node)
    }

    pub(super) fn after_object_part(
        &mut self,
        mut object: Object,
        flow: Flow,
        node: Id,
    ) -> Turn<'a> {
        if flow == Flow::Leave {
            self.skip_past(Kind::CloseBrace);
            return Turn::LEAVE;
        }
        let next = self.peek();
        if object.items.len() % 2 == 1 {
            object.items.push(node);
            return self.after_object_value(object, next);
        }
        let (summary, detail) = match next.kind {
            Kind::Equals | Kind::Colon => {
                self.take();
                object.items.push(self.nodes.key(node));
                return Turn::Ask(Frame::Object(object));
            }
            Kind::Newline | Kind::Comma => ("Missing attribute value", "Expected an attribute value, introduced by an equals sign (\"=\")."),
            Kind::Name => (SEPARATOR, "Expected an equals sign (\"=\") to mark the beginning of the attribute value. If you intended to given an attribute name containing periods or spaces, write the name in quotes to create a string literal."),
            Kind::End => return self.unterminated_object(object.open),
            _ => (SEPARATOR, "Expected an equals sign (\"=\") to mark the beginning of the attribute value."),
        };
        let turn = self.no_collection(next, summary, detail);
        self.skip_past(Kind::CloseBrace);
        turn
    }

    fn after_object_value(&mut self, object: Object, next: Token) -> Turn<'a> {
        match next.kind {
            Kind::Newline | Kind::Comma => {
                self.take();
            }
            Kind::CloseBrace => {}
            Kind::End => return self.unterminated_object(object.open),
            _ => {
                let turn = self.no_collection(
                    next,
                    "Missing attribute separator",
                    "Expected a newline or comma to mark the beginning of the next attribute.",
                );
                self.skip_past(Kind::CloseBrace);
                return turn;
            }
        }
        self.next_key(object)
    }

    fn unterminated_object(&mut self, open: Token) -> Turn<'a> {
        self.no_collection(open, "Unterminated object constructor expression", "There is no corresponding closing brace before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file.")
    }
}
