//! Calls of functions.

use super::{
    token::{Kind, Token},
    Flow, Parser, Span,
};

impl Parser<'_> {
    pub(super) fn call(&mut self, name: Token) -> Flow {
        while self.accept(Kind::Scope).is_some() {
            if self.accept(Kind::Name).is_none() {
                return self.call_error("Missing function name", "Function scope resolution symbol :: must be followed by a function name in this scope.");
            }
        }
        let Some(open) = self.accept(Kind::OpenParenthesis) else {
            return self.call_error("Missing open parenthesis", "Function selector must be followed by an open parenthesis to begin the function call.");
        };
        self.with_lines(true, |parser| parser.arguments((name.from, open.to)))
    }

    fn call_error(&mut self, summary: &'static str, detail: &'static str) -> Flow {
        let next = self.peek();
        let flow = self.error(next.span(), summary, detail);
        self.take();
        while !matches!(self.take().kind, Kind::OpenParenthesis | Kind::End) {}
        self.skip_past(Kind::CloseParenthesis);
        flow
    }

    fn arguments(&mut self, name: Span) -> Flow {
        loop {
            if self.accept(Kind::CloseParenthesis).is_some() {
                return Flow::Go;
            }
            if self.expression() == Flow::Leave {
                self.skip_past(Kind::CloseParenthesis);
                return Flow::Leave;
            }
            let next = self.peek();
            let flow = match next.kind {
                Kind::Comma => {
                    self.take();
                    continue;
                }
                Kind::CloseParenthesis => continue,
                Kind::Ellipsis => {
                    self.take();
                    if self.accept(Kind::CloseParenthesis).is_some() {
                        return Flow::Go;
                    }
                    self.first_error(next.span(), "Missing closing parenthesis", "An expanded function argument (with ...) must be immediately followed by closing parentheses.")
                }
                Kind::End => self.error(name, "Unterminated function call", "There is no closing parenthesis for this function call before the end of the file. This may be caused by incorrect parenthesis nesting elsewhere in this file."),
                _ => {
                    self.take();
                    self.error(next.span(), "Missing argument separator", "A comma is required to separate each function argument from the next.")
                }
            };
            self.skip_past(Kind::CloseParenthesis);
            return flow;
        }
    }
}
