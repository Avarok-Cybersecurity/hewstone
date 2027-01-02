//! Values: what stands between operators, without what may follow it.

use super::{
    steps::{Frame, Turn},
    token::{Kind, Token},
    Diagnostic, Flow, Parser,
};
use crate::{
    convert::number,
    tree::{Id, NO_NODE},
};

impl<'a> Parser<'a> {
    pub(super) fn value(&mut self) -> Turn<'a> {
        let token = self.peek();
        let node = match token.kind {
            Kind::Number => {
                self.take();
                self.check_number(token);
                self.nodes.literal("number", token.span())
            }
            Kind::Name => {
                self.take();
                if matches!(self.peek().kind, Kind::OpenParenthesis | Kind::Scope) {
                    return self.call(token);
                }
                self.nodes.name(self.text_of(token), token.span())
            }
            Kind::OpenQuote | Kind::OpenHeredoc => {
                self.take();
                return self.template(token);
            }
            Kind::OpenParenthesis => {
                self.take();
                self.free = true;
                return Turn::Ask(Frame::Parentheses(token, self.found.len()));
            }
            Kind::OpenBracket => {
                self.take();
                return self.array(token);
            }
            Kind::OpenBrace => {
                self.take();
                return self.object(token);
            }
            _ => return Turn::Value(self.no_value(token), NO_NODE),
        };
        Turn::Value(Flow::Go, node)
    }

    pub(super) fn after_group(
        &mut self,
        open: Token,
        before: usize,
        flow: Flow,
        node: Id,
    ) -> Turn<'a> {
        // Any message from inside, also a harmless one, ends the whole expression.
        if flow == Flow::Leave || self.found.len() > before {
            self.recovering = true;
            self.skip_past(Kind::CloseParenthesis);
            return Turn::LEAVE;
        }
        if let Some(close) = self.accept(Kind::CloseParenthesis) {
            return Turn::Value(Flow::Go, self.nodes.group((open.from, close.to), node));
        }
        let next = self.take();
        let flow = self.error(
            next.span(),
            "Unbalanced parentheses",
            "Expected a closing parenthesis to terminate the expression.",
        );
        Turn::Value(flow, NO_NODE)
    }

    pub(super) fn check_number(&mut self, token: Token) {
        let text = self.text_of(token);
        if number::length(text.as_bytes()) != text.len() || number::is_out_of_range(text) {
            self.note(Diagnostic::new(
                token.span(),
                "Invalid number literal",
                "Failed to recognize the value of this number literal.",
            ));
        }
    }

    fn no_value(&mut self, token: Token) -> Flow {
        // A message about this expression includes what stands in its place.
        self.value_end = token.to;
        match token.kind {
            Kind::End => self.first_error(
                token.span(),
                "Missing expression",
                "Expected the start of an expression, but found the end of the file.",
            ),
            _ => self.first_error(
                token.span(),
                "Invalid expression",
                "Expected the start of an expression, but found an invalid expression token.",
            ),
        }
    }
}
