//! Calls of functions.

use super::{
    steps::{Frame, Turn},
    token::{Kind, Token},
    Flow, Parser, Span,
};
use crate::tree::{Call, Id, Kind as NodeKind, NO_NODE};
use alloc::{boxed::Box, vec, vec::Vec};

/// A call whose arguments are being read.
pub struct Arguments {
    name: Span,
    words: Vec<Span>,
    open: Span,
    list: Vec<Id>,
}

impl<'a> Parser<'a> {
    /// A call after its first name.
    pub(super) fn call(&mut self, first: Token) -> Turn<'a> {
        let mut words = vec![first.span()];
        while self.accept(Kind::Scope).is_some() {
            let Some(next) = self.accept(Kind::Name) else {
                return self.call_error("Missing function name", "Function scope resolution symbol :: must be followed by a function name in this scope.");
            };
            words.push(next.span());
        }
        let Some(open) = self.accept(Kind::OpenParenthesis) else {
            return self.call_error("Missing open parenthesis", "Function selector must be followed by an open parenthesis to begin the function call.");
        };
        self.free = true;
        let name = (first.from, words.last().map_or(first.to, |word| word.1));
        self.next_argument(Arguments { name, words, open: open.span(), list: Vec::new() })
    }

    fn call_error(&mut self, summary: &'static str, detail: &'static str) -> Turn<'a> {
        let next = self.peek();
        let flow = self.error(next.span(), summary, detail);
        self.take();
        while !matches!(self.take().kind, Kind::OpenParenthesis | Kind::End) {}
        self.skip_past(Kind::CloseParenthesis);
        Turn::Value(flow, NO_NODE)
    }

    fn next_argument(&mut self, call: Arguments) -> Turn<'a> {
        match self.accept(Kind::CloseParenthesis) {
            Some(close) => self.end_call(call, close, false),
            None => Turn::Ask(Frame::Call(call)),
        }
    }

    fn end_call(&mut self, call: Arguments, close: Token, expanded: bool) -> Turn<'a> {
        let Arguments { name, words, open, list } = call;
        let parts = Call { name, words, open, close: close.span(), expanded };
        let (span, range) = ((name.0, close.to), (name.0, open.1));
        let node = self.nodes.add(NodeKind::Call(Box::new(parts)), span, range, list);
        Turn::Value(Flow::Go, node)
    }

    pub(super) fn after_argument(&mut self, mut call: Arguments, flow: Flow, node: Id) -> Turn<'a> {
        if flow == Flow::Leave {
            self.skip_past(Kind::CloseParenthesis);
            return Turn::LEAVE;
        }
        call.list.push(node);
        let next = self.peek();
        let flow = match next.kind {
            Kind::Comma => {
                self.take();
                return self.next_argument(call);
            }
            Kind::CloseParenthesis => return self.next_argument(call),
            Kind::Ellipsis => {
                self.take();
                if let Some(close) = self.accept(Kind::CloseParenthesis) {
                    return self.end_call(call, close, true);
                }
                self.first_error(next.span(), "Missing closing parenthesis", "An expanded function argument (with ...) must be immediately followed by closing parentheses.")
            }
            Kind::End => self.error((call.name.0, call.open.1), "Unterminated function call", "There is no closing parenthesis for this function call before the end of the file. This may be caused by incorrect parenthesis nesting elsewhere in this file."),
            _ => {
                self.take();
                self.error(next.span(), "Missing argument separator", "A comma is required to separate each function argument from the next.")
            }
        };
        self.skip_past(Kind::CloseParenthesis);
        Turn::Value(flow, NO_NODE)
    }
}
