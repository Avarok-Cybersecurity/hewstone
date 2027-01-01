//! Where reading goes on after an error.

use super::{token::Kind, Parser};

impl Parser<'_> {
    /// Takes everything up to and with the token that closes this construct. Only tokens of the same pair are
    /// counted: in `[1 (]` the array ends at the bracket.
    pub(super) fn skip_past(&mut self, close: Kind) {
        let mut open = 0usize;
        loop {
            let kind = self.take().kind;
            match kind {
                Kind::End => return,
                _ if kind == close && open == 0 => return,
                _ if kind == close => open -= 1,
                _ if kind.closer() == Some(close) => open += 1,
                _ => {}
            }
        }
    }

    /// Takes everything up to and with the next line end that is not inside brackets.
    pub(super) fn skip_line(&mut self) {
        loop {
            match self.take().kind {
                Kind::Newline | Kind::End => return,
                kind => {
                    if let Some(close) = kind.closer() {
                        self.skip_past(close);
                    }
                }
            }
        }
    }
}
