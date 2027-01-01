//! Expressions.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser,
};
use crate::convert::number;
use alloc::format;

const INDEX: &str = "Invalid legacy index syntax";

impl Parser<'_> {
    /// After a serious error, every other message ends the expression too.
    fn leave_if_new(&self, before: usize, flow: Flow) -> Flow {
        if self.recovering && self.found.len() > before {
            Flow::Leave
        } else {
            flow
        }
    }

    pub(super) fn expression(&mut self) -> Flow {
        let before = self.found.len();
        let flow = self.condition();
        self.leave_if_new(before, flow)
    }

    fn condition(&mut self) -> Flow {
        self.deeper(|parser| {
            if parser.operations() == Flow::Leave {
                return Flow::Leave;
            }
            if parser.accept(Kind::Question).is_none() {
                return Flow::Go;
            }
            if parser.expression() == Flow::Leave {
                return Flow::Leave;
            }
            if parser.accept(Kind::Colon).is_none() {
                let next = parser.peek();
                parser.note(Diagnostic::new(next.span(), "Missing false expression in conditional", "The conditional operator (...?...:...) requires a false expression, delimited by a colon."));
                return Flow::Go;
            }
            parser.expression()
        })
    }

    fn operations(&mut self) -> Flow {
        loop {
            while matches!(self.peek().kind, Kind::Minus | Kind::Not) {
                self.take();
            }
            if self.term() == Flow::Leave {
                return Flow::Leave;
            }
            if !matches!(self.peek().kind, Kind::Operator | Kind::Star | Kind::Minus) {
                return Flow::Go;
            }
            self.take();
        }
    }

    /// A value with everything that follows it: members, elements, all members.
    fn term(&mut self) -> Flow {
        let before = self.found.len();
        let mut flow = self.value();
        // The `*` of a `.*` that is not ended by a bracket yet.
        let mut star: Option<Token> = None;
        loop {
            // A value or a member that is missing does not keep the next ones from being read.
            let next = match self.peek().kind {
                Kind::Dot => {
                    self.take();
                    self.member(&mut star)
                }
                Kind::OpenBracket => {
                    self.take();
                    star = None;
                    self.element()
                }
                _ => return self.leave_if_new(before, flow),
            };
            if next == Flow::Leave {
                flow = next;
            }
        }
    }

    fn member(&mut self, star: &mut Option<Token>) -> Flow {
        let next = self.peek();
        let text = self.text_of(next);
        match (next.kind, star.as_ref()) {
            (Kind::Name, _) => {
                self.take();
            }
            (Kind::Number, _) => {
                self.take();
                if let Some((first, second)) = text.split_once('.') {
                    let (place, how) = match star {
                        Some(star) => (star.span(), " with a full splat expression [*]"),
                        None => (next.span(), ""),
                    };
                    self.note(Diagnostic::new(place, INDEX, format!("When using the legacy index syntax, chaining two indexes together is not permitted. Use the proper index syntax{how} instead, like [{first}][{second}].")));
                } else {
                    self.check_number(next);
                }
            }
            (Kind::Star, None) => *star = Some(self.take()),
            (Kind::Star, Some(_)) => {
                return self.first_error(next.span(), "Nested splat expression not allowed", "A splat expression (*) cannot be used inside another attribute-only splat expression.");
            }
            _ => {
                let (summary, detail) =
                    ("Invalid attribute name", "An attribute name is required after a dot.");
                return match star.take() {
                    Some(star) => self.first_error(star.span(), summary, detail),
                    None => self.error(next.span(), summary, detail),
                };
            }
        }
        Flow::Go
    }

    /// What is in the brackets after a value, with the closing one.
    fn element(&mut self) -> Flow {
        // `[*]` stands on one line.
        let star = self.with_lines(false, |parser| parser.accept(Kind::Star).is_some());
        self.with_lines(!star, |parser| {
            if !star && parser.expression() == Flow::Leave {
                parser.skip_past(Kind::CloseBracket);
                return Flow::Leave;
            }
            if parser.accept(Kind::CloseBracket).is_some() {
                return Flow::Go;
            }
            if parser.recovering {
                parser.take();
                return Flow::Go;
            }
            if star {
                parser.take();
            }
            let place = parser.skip_past(Kind::CloseBracket).span();
            if star {
                parser.first_error(place, "Missing close bracket on splat index", "The star for a full splat operator must be immediately followed by a closing bracket (\"]\").")
            } else {
                parser.first_error(place, "Missing close bracket on index", "The index operator must end with a closing bracket (\"]\").")
            }
        })
    }

    fn value(&mut self) -> Flow {
        let token = self.peek();
        match token.kind {
            Kind::Number => {
                self.take();
                self.check_number(token);
                Flow::Go
            }
            Kind::Name => {
                self.take();
                match self.peek().kind {
                    Kind::OpenParenthesis | Kind::Scope => self.call(token),
                    _ => Flow::Go,
                }
            }
            Kind::OpenQuote | Kind::OpenHeredoc => {
                self.take();
                self.template(token.kind)
            }
            Kind::OpenParenthesis => {
                self.take();
                self.with_lines(true, |parser| {
                    let before = parser.found.len();
                    let flow = parser.expression();
                    // Any message from inside, also a harmless one, ends the whole expression.
                    if flow == Flow::Leave || parser.found.len() > before {
                        parser.recovering = true;
                        parser.skip_past(Kind::CloseParenthesis);
                        return Flow::Leave;
                    }
                    if parser.accept(Kind::CloseParenthesis).is_some() {
                        return Flow::Go;
                    }
                    let next = parser.take();
                    parser.error(
                        next.span(),
                        "Unbalanced parentheses",
                        "Expected a closing parenthesis to terminate the expression.",
                    )
                })
            }
            Kind::OpenBracket => {
                self.take();
                self.with_lines(true, |parser| parser.array(token))
            }
            Kind::OpenBrace => {
                self.take();
                self.with_lines(true, |parser| parser.object(token))
            }
            _ => self.no_value(token),
        }
    }

    fn check_number(&mut self, token: Token) {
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
