//! Where reading goes on after an error.

use super::{
    token::{Kind, Token},
    Parser,
};
use alloc::vec::Vec;

impl Parser<'_> {
    /// Takes everything up to and with the token that closes this construct. Only tokens of the same pair are
    /// counted: in `[1 (]` the array ends at the bracket. Returns that token, or the end of the text.
    pub(super) fn skip_past(&mut self, close: Kind) -> Token {
        let mut open = 0usize;
        loop {
            let token = self.take();
            match token.kind {
                Kind::End => {
                    self.value_end = token.to;
                    return token;
                }
                kind if kind == close && open == 0 => return token,
                kind if kind == close => open -= 1,
                kind if kind.closer() == Some(close) => open += 1,
                _ => {}
            }
        }
    }

    /// Takes everything up to and with the next line end that is not inside brackets.
    /// Here a closing bracket also ends what is open inside its pair, and everything if it has no pair.
    pub(super) fn skip_line(&mut self) {
        let mut open = Vec::new();
        loop {
            match self.take().kind {
                Kind::End => return,
                Kind::Newline if open.is_empty() => return,
                kind => {
                    if let Some(closer) = kind.closer() {
                        open.push(closer);
                    } else if kind.is_closer() {
                        while open.pop().is_some_and(|expected| expected != kind) {}
                    }
                }
            }
        }
    }
}
