//! Arrays, objects, `for` expressions and calls.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};

const FOR: &str = "Invalid 'for' expression";
const SEPARATOR: &str = "Missing key/value separator";

impl Parser<'_> {
    pub(super) fn array(&mut self, open: Token) -> Flow {
        if self.word("for") {
            return self.for_expression(Kind::CloseBracket);
        }
        loop {
            if self.accept(Kind::CloseBracket).is_some() {
                return Flow::Go;
            }
            if self.expression() == Flow::Leave {
                self.skip_past(Kind::CloseBracket);
                return Flow::Leave;
            }
            let next = self.peek();
            match next.kind {
                Kind::Comma => {
                    self.take();
                    continue;
                }
                Kind::CloseBracket => continue,
                _ => {}
            }
            let flow = if next.kind == Kind::End {
                self.first_error(open.span(), "Unterminated tuple constructor expression", "There is no corresponding closing bracket before the end of the file. This may be caused by incorrect bracket nesting elsewhere in this file.")
            } else {
                self.first_error(
                    next.span(),
                    "Missing item separator",
                    "Expected a comma to mark the beginning of the next item.",
                )
            };
            self.skip_past(Kind::CloseBracket);
            return flow;
        }
    }

    pub(super) fn object(&mut self, open: Token) -> Flow {
        if self.word("for") {
            return self.for_expression(Kind::CloseBrace);
        }
        self.free = false;
        loop {
            while self.accept(Kind::Newline).is_some() {}
            if self.accept(Kind::CloseBrace).is_some() {
                return Flow::Go;
            }
            if self.expression() == Flow::Leave {
                self.skip_past(Kind::CloseBrace);
                return Flow::Leave;
            }
            let next = self.peek();
            let wrong = match next.kind {
                Kind::Equals | Kind::Colon => None,
                Kind::Newline | Kind::Comma => Some(("Missing attribute value", "Expected an attribute value, introduced by an equals sign (\"=\").")),
                Kind::Name => Some((SEPARATOR, "Expected an equals sign (\"=\") to mark the beginning of the attribute value. If you intended to given an attribute name containing periods or spaces, write the name in quotes to create a string literal.")),
                Kind::End => return self.unterminated_object(open),
                _ => Some((SEPARATOR, "Expected an equals sign (\"=\") to mark the beginning of the attribute value.")),
            };
            if let Some((summary, detail)) = wrong {
                let flow = self.first_error(next.span(), summary, detail);
                self.skip_past(Kind::CloseBrace);
                return flow;
            }
            self.take();
            if self.expression() == Flow::Leave {
                self.skip_past(Kind::CloseBrace);
                return Flow::Leave;
            }
            let next = self.peek();
            match next.kind {
                Kind::Newline | Kind::Comma => {
                    self.take();
                }
                Kind::CloseBrace => {}
                Kind::End => return self.unterminated_object(open),
                _ => {
                    let flow = self.first_error(
                        next.span(),
                        "Missing attribute separator",
                        "Expected a newline or comma to mark the beginning of the next attribute.",
                    );
                    self.skip_past(Kind::CloseBrace);
                    return flow;
                }
            }
        }
    }

    fn unterminated_object(&mut self, open: Token) -> Flow {
        self.first_error(open.span(), "Unterminated object constructor expression", "There is no corresponding closing brace before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file.")
    }

    /// After the word `for`, up to and with the closing token.
    fn for_expression(&mut self, close: Kind) -> Flow {
        self.free = true;
        let flow = self.for_parts(close);
        if flow == Flow::Leave {
            self.skip_past(close);
        }
        flow
    }

    fn for_parts(&mut self, close: Kind) -> Flow {
        let object = close == Kind::CloseBrace;
        let mut wrong = [
            "For expression requires variable name after 'for'.",
            "For expression requires value variable name after comma.",
        ]
        .into_iter();
        while let Some(detail) = wrong.next() {
            if self.accept(Kind::Name).is_none() {
                return self.for_error(detail, close);
            }
            if wrong.len() > 0 && self.accept(Kind::Comma).is_none() {
                break;
            }
        }
        if !self.word("in") {
            return self.for_error(
                "For expression requires the 'in' keyword after its name declarations.",
                close,
            );
        }
        if self.expression() == Flow::Leave {
            return Flow::Leave;
        }
        if self.accept(Kind::Colon).is_none() {
            return self.for_error(
                "For expression requires a colon after the collection expression.",
                close,
            );
        }
        let Some(first) = self.spanned() else { return Flow::Leave };
        let mut value = None;
        if self.accept(Kind::Arrow).is_some() {
            let Some(found) = self.spanned() else { return Flow::Leave };
            value = Some(found);
        }
        let group = self.accept(Kind::Ellipsis);
        if self.word("if") && self.expression() == Flow::Leave {
            return Flow::Leave;
        }
        let flow = if self.accept(close).is_some() {
            Flow::Go
        } else {
            self.for_error("Extra characters after the end of the 'for' expression.", close)
        };
        match (object, value, group) {
            (false, value, group) => {
                if value.is_some() {
                    self.note(Diagnostic::new(
                        first,
                        FOR,
                        "Key expression is not valid when building a tuple.",
                    ));
                }
                if let Some(group) = group {
                    self.note(Diagnostic::new(
                        group.span(),
                        FOR,
                        "Grouping ellipsis (...) cannot be used when building a tuple.",
                    ));
                }
            }
            (true, None, _) => self.note(Diagnostic::new(
                first,
                FOR,
                "Key expression is required when building an object.",
            )),
            (true, Some(_), _) => {}
        }
        flow
    }

    /// Reads an expression and says where it is.
    fn spanned(&mut self) -> Option<Span> {
        let from = self.peek().from;
        (self.expression() == Flow::Go).then(|| (from, self.value_end))
    }

    fn for_error(&mut self, detail: &'static str, close: Kind) -> Flow {
        let next = self.peek();
        let flow = self.first_error(next.span(), FOR, detail);
        if flow == Flow::Go {
            self.skip_past(close);
        }
        flow
    }

    /// A call after its first name.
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
