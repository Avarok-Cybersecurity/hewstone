//! Tokens of fixed characters.

use super::token::Kind;

/// The length of a `$` or `%` at the start of a text that is only itself, or of `$${`. Each is a token.
/// At the very end of the text it is none.
pub fn sign_length(text: &[u8]) -> usize {
    match text {
        [b'$', b'$', b'{', ..] | [b'%', b'%', b'{', ..] => 3,
        [b'$' | b'%', _, ..] => 1,
        _ => 0,
    }
}

/// A token of fixed characters.
pub fn simple(rest: &[u8]) -> Option<(Kind, usize)> {
    Some(match rest {
        [b'.', b'.', b'.', ..] => (Kind::Ellipsis, 3),
        [b'=', b'>', ..] => (Kind::Arrow, 2),
        [b':', b':', ..] => (Kind::Scope, 2),
        [b'=' | b'!' | b'<' | b'>', b'=', ..] | [b'&', b'&', ..] | [b'|', b'|', ..] => {
            (Kind::Operator, 2)
        }
        [byte, ..] => {
            let kind = match byte {
                b'=' => Kind::Equals,
                b':' => Kind::Colon,
                b',' => Kind::Comma,
                b'.' => Kind::Dot,
                b'?' => Kind::Question,
                b'*' => Kind::Star,
                b'-' => Kind::Minus,
                b'!' => Kind::Not,
                b'+' | b'/' | b'%' | b'<' | b'>' => Kind::Operator,
                b'[' => Kind::OpenBracket,
                b']' => Kind::CloseBracket,
                b'(' => Kind::OpenParenthesis,
                b')' => Kind::CloseParenthesis,
                b'&' | b'|' | b'^' | b'~' => Kind::Bitwise,
                b';' => Kind::Semicolon,
                b'\'' => Kind::SingleQuote,
                b'`' => Kind::Backtick,
                _ => return None,
            };
            (kind, 1)
        }
        [] => return None,
    })
}
