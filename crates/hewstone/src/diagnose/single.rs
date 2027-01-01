//! Blocks on one line.

use super::{
    body::{REQUIRED, REQUIRED_HERE, USE_EQUALS},
    token::{Kind, Token},
    Flow, Parser,
};
use alloc::format;

const INVALID_SINGLE: &str = "Invalid single-argument block definition";

impl Parser<'_> {
    /// The only attribute of a block on one line.
    pub(super) fn single(&mut self, open: Token, name: Token) -> Flow {
        let before = self.found.len();
        // Before the value is complete, the rest of the line is skipped first, even with the closing brace.
        if name.kind != Kind::Name {
            let _ = self.error(name.span(), REQUIRED, REQUIRED_HERE);
            self.take();
            return self.end_of_wrong_single(open, before);
        }
        self.take();
        let next = self.peek();
        match next.kind {
            Kind::Equals => self.take(),
            Kind::OpenBrace | Kind::OpenQuote | Kind::Name => {
                let text = self.text_of(name);
                let _ = self.error((name.from, next.to), "Argument definition required", format!("A single-line block definition can contain only a single argument. If you meant to define argument \"{text}\", use an equals sign to assign it a value. To define a nested block, place it on a line of its own within its parent block."));
                return self.end_of_wrong_single(open, before);
            }
            _ => {
                let _ = self.error(name.span(), REQUIRED, USE_EQUALS);
                return self.end_of_wrong_single(open, before);
            }
        };
        if self.value_of_attribute() == Flow::Leave {
            return self.end_of_wrong_single(open, before);
        }
        self.end_of_single(open, before)
    }

    fn end_of_wrong_single(&mut self, open: Token, before: usize) -> Flow {
        self.skip_line();
        self.end_of_single(open, before)
    }

    fn end_of_single(&mut self, open: Token, before: usize) -> Flow {
        let inside = self.found.split_off(before);
        let flow = self.close_single(open);
        // What is wrong with the value comes after what is wrong with the block.
        self.found.extend(inside);
        flow
    }

    fn close_single(&mut self, open: Token) -> Flow {
        let next = self.peek();
        match next.kind {
            Kind::CloseBrace => {
                self.take();
                Flow::Go
            }
            Kind::Comma => self.error(next.span(), INVALID_SINGLE, "Single-line block syntax can include only one argument definition. To define multiple arguments, use the multi-line block syntax with one argument definition per line."),
            Kind::Newline => self.error(next.span(), INVALID_SINGLE, "An argument definition on the same line as its containing block creates a single-line block definition, which must also be closed on the same line. Place the block's closing brace immediately after the argument definition."),
            Kind::End => {
                self.unclosed(open);
                Flow::Leave
            }
            _ => {
                let _ = self.first_error(next.span(), INVALID_SINGLE, "A single-line block definition must end with a closing brace immediately after its single argument definition.");
                Flow::Leave
            }
        }
    }
}
