//! The smallest parts of the text, and how to find them.

use super::lexer::Lexer;
use crate::unicode::Unicode;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Name,
    Number,
    Newline,
    /// `=`, `:`, `::`, `=>`, `,`, `.`, `...`, `?`, `*`, `-`, `!`.
    Equals,
    Colon,
    Scope,
    Arrow,
    Comma,
    Dot,
    Ellipsis,
    Question,
    Star,
    Minus,
    Not,
    /// Every operator that only stands between two values.
    Operator,
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    OpenParenthesis,
    CloseParenthesis,
    OpenQuote,
    CloseQuote,
    OpenHeredoc,
    CloseHeredoc,
    /// `${` and `%{`, with a `~`.
    Interpolation,
    Directive,
    /// The `}` or `~}` of either.
    EndSequence,
    /// Text in a string, which has escapes, and in a heredoc, which has none.
    Quoted,
    Plain,
    /// Line ends in a string.
    QuotedNewline,
    /// `&`, `|`, `^` and `~`.
    Bitwise,
    Semicolon,
    SingleQuote,
    Backtick,
    Unknown,
    End,
}

impl Kind {
    /// The token that closes what this one opens.
    pub fn closer(self) -> Option<Self> {
        Some(match self {
            Self::OpenBrace => Self::CloseBrace,
            Self::OpenBracket => Self::CloseBracket,
            Self::OpenParenthesis => Self::CloseParenthesis,
            Self::OpenQuote => Self::CloseQuote,
            Self::OpenHeredoc => Self::CloseHeredoc,
            Self::Interpolation | Self::Directive => Self::EndSequence,
            _ => return None,
        })
    }

    pub fn is_closer(self) -> bool {
        matches!(
            self,
            Self::CloseBrace
                | Self::CloseBracket
                | Self::CloseParenthesis
                | Self::CloseQuote
                | Self::CloseHeredoc
                | Self::EndSequence
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub from: usize,
    pub to: usize,
}

/// All tokens of a text. The last one is [`Kind::End`]. Comments on part of a line are left out; one that runs
/// to the end of its line is a [`Kind::Newline`].
pub fn tokens(text: &str, unicode: &Unicode) -> Vec<Token> {
    let mut lexer = Lexer::new(text, unicode);
    while lexer.next() {}
    lexer.tokens
}
