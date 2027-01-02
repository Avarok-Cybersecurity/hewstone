//! Tokens of the text in strings and heredocs.

use super::{
    lexer::{Lexer, Mode},
    signs::{heredoc_sign_length, sign_length},
    token::Kind,
};
use crate::convert::heredoc::marker_line;

impl<'a> Lexer<'a> {
    /// `${` or `%{` where the text of a string or heredoc goes on.
    fn sequence(&mut self) -> bool {
        let rest = self.rest();
        let kind = match rest {
            [b'$', b'{', ..] => Kind::Interpolation,
            [b'%', b'{', ..] => Kind::Directive,
            _ => return false,
        };
        let length = if rest.get(2) == Some(&b'~') { 3 } else { 2 };
        if let Some(Mode::Heredoc { line_start, .. }) = self.modes.last_mut() {
            *line_start = false;
        }
        self.open(kind, length, Mode::Code { braces: 0, sequence: true });
        true
    }

    pub(super) fn quoted(&mut self) {
        let rest = self.rest();
        match rest {
            [b'"', ..] => {
                self.modes.pop();
                return self.push(Kind::CloseQuote, 1);
            }
            [b'\n' | b'\r', ..] => {
                let length = rest.iter().take_while(|byte| matches!(byte, b'\n' | b'\r')).count();
                return self.push(Kind::QuotedNewline, length);
            }
            _ if self.sequence() => return,
            _ => {}
        }
        let mut length = sign_length(rest);
        while length == 0 || !matches!(rest[0], b'$' | b'%') {
            match rest[length..] {
                [] | [b'"' | b'\n' | b'\r', ..] => break,
                // At the end of the text a `$` or `%` cannot be read either.
                [b'\\', b'\n' | b'\r', ..] | [b'\\' | b'$' | b'%'] => {
                    if length > 0 {
                        self.push(Kind::Quoted, length);
                    }
                    return self.push(Kind::Unknown, 1);
                }
                [b'$' | b'%', ..] => break,
                [b'\\', ..] => length += 2,
                _ => length += 1,
            }
        }
        self.push(Kind::Quoted, length);
    }

    pub(super) fn heredoc(&mut self, marker: &'a str, line_start: bool) {
        let rest = self.rest();
        if line_start {
            if let Some(length) = marker_line(&self.text[self.at..], marker) {
                self.modes.pop();
                return self.push(Kind::CloseHeredoc, length);
            }
        }
        if self.sequence() {
            return;
        }
        let mut length = heredoc_sign_length(rest);
        let ended = loop {
            match rest[length..] {
                _ if length > 0 && matches!(rest[0], b'$' | b'%') => {
                    break rest[length - 1] == b'\n';
                }
                [] => break false,
                [b'\n', ..] => {
                    length += 1;
                    break true;
                }
                [b'\r', b'\n', ..] => length += 1,
                // The rest of the text cannot be read.
                [b'\r', ..] | [b'$' | b'%'] => {
                    if length > 0 {
                        self.push(Kind::Plain, length);
                    }
                    return self.push(Kind::Unknown, self.text.len() - self.at);
                }
                [b'$' | b'%', ..] => break false,
                _ => length += 1,
            }
        };
        self.push(Kind::Plain, length);
        if let Some(Mode::Heredoc { line_start, .. }) = self.modes.last_mut() {
            *line_start = ended;
        }
    }
}
