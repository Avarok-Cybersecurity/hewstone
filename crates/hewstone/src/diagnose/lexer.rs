//! Splits any text into tokens, also text that is wrong.

use super::{
    signs::simple,
    token::{Kind, Token},
};
use crate::{convert::number, unicode::Unicode};
use alloc::{vec, vec::Vec};

/// What the text at the current place is part of.
#[derive(Clone, Copy)]
pub enum Mode<'a> {
    /// With the number of braces that are open. In a sequence, the one brace more ends it.
    Code {
        braces: usize,
        sequence: bool,
    },
    Quoted,
    Heredoc {
        marker: &'a str,
        line_start: bool,
    },
}

pub struct Lexer<'a> {
    pub(super) text: &'a str,
    pub(super) unicode: &'a Unicode,
    pub(super) at: usize,
    pub(super) modes: Vec<Mode<'a>>,
    pub tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    pub fn new(text: &'a str, unicode: &'a Unicode) -> Self {
        let at = if text.starts_with('\u{feff}') { 3 } else { 0 };
        Self {
            text,
            unicode,
            at,
            modes: vec![Mode::Code { braces: 0, sequence: false }],
            tokens: Vec::new(),
        }
    }

    /// Adds the next token. False at the end of the text.
    pub fn next(&mut self) -> bool {
        if self.at >= self.text.len() {
            self.push(Kind::End, 0);
            return false;
        }
        match self.modes.last().copied() {
            Some(Mode::Quoted) => self.quoted(),
            Some(Mode::Heredoc { marker, line_start }) => self.heredoc(marker, line_start),
            _ => self.code(),
        }
        true
    }

    pub(super) fn rest(&self) -> &'a [u8] {
        &self.text.as_bytes()[self.at..]
    }

    pub(super) fn push(&mut self, kind: Kind, length: usize) {
        let from = self.at;
        self.at += length;
        self.tokens.push(Token { kind, from, to: self.at });
    }

    pub(super) fn open(&mut self, kind: Kind, length: usize, mode: Mode<'a>) {
        self.push(kind, length);
        self.modes.push(mode);
    }

    pub(super) fn character(&self) -> usize {
        self.text[self.at..].chars().next().map_or(1, char::len_utf8)
    }

    fn code(&mut self) {
        let rest = self.rest();
        let (kind, length) = match rest {
            [b' ' | b'\t', ..] => {
                self.at += 1;
                return;
            }
            [b'\n', ..] => (Kind::Newline, 1),
            [b'\r', b'\n', ..] => (Kind::Newline, 2),
            [b'#', ..] | [b'/', b'/', ..] => match rest.iter().position(|byte| *byte == b'\n') {
                Some(end) => (Kind::Newline, end + 1),
                None => {
                    self.at = self.text.len();
                    return;
                }
            },
            [b'/', b'*', ..] => match self.text[self.at + 2..].find("*/") {
                Some(length) => {
                    self.at += length + 4;
                    return;
                }
                None => (Kind::Operator, 1),
            },
            [b'0'..=b'9', ..] => (Kind::Number, number::wrong_length(rest)),
            [b'"', ..] => return self.open(Kind::OpenQuote, 1, Mode::Quoted),
            [b'<', b'<', ..] => match self.heredoc_start() {
                Some((length, marker)) => {
                    return self.open(
                        Kind::OpenHeredoc,
                        length,
                        Mode::Heredoc { marker, line_start: true },
                    );
                }
                None => (Kind::Operator, 1),
            },
            [b'{', ..] => return self.brace(true, 1),
            [b'}', ..] => return self.brace(false, 1),
            [b'~', b'}', ..] => return self.brace(false, 2),
            _ => match self.name_length() {
                0 => simple(rest).unwrap_or((Kind::Unknown, self.character())),
                length => (Kind::Name, length),
            },
        };
        self.push(kind, length);
    }

    /// A brace, which may be the end of a sequence.
    fn brace(&mut self, open: bool, length: usize) {
        let mut ends = false;
        if let Some(Mode::Code { braces, sequence }) = self.modes.last_mut() {
            match (open, *braces) {
                (true, _) => *braces += 1,
                (false, 0) => ends = *sequence,
                (false, _) => *braces -= 1,
            }
        }
        if ends {
            self.modes.pop();
        }
        // `~}` is no brace, wherever it stands.
        if ends || length == 2 {
            self.push(Kind::EndSequence, length);
        } else {
            self.push(if open { Kind::OpenBrace } else { Kind::CloseBrace }, length);
        }
    }

    fn name_length(&self) -> usize {
        let inside = |(at, character): (usize, char)| match character {
            'a'..='z' | 'A'..='Z' | '_' => true,
            '0'..='9' | '-' => at > 0,
            '\0'..='\x7f' => false,
            _ if at == 0 => self.unicode.starts_name(character),
            _ => self.unicode.continues_name(character),
        };
        let text = &self.text[self.at..];
        text.char_indices().find(|next| !inside(*next)).map_or(text.len(), |(at, _)| at)
    }

    /// The length of `<<NAME` with the line end after it, and the name.
    fn heredoc_start(&self) -> Option<(usize, &'a str)> {
        let from = self.at + if self.rest().get(2) == Some(&b'-') { 3 } else { 2 };
        let length =
            Lexer { at: from, tokens: Vec::new(), modes: Vec::new(), ..*self }.name_length();
        let marker = &self.text[from..from + length];
        let line_end = match self.text.as_bytes()[from + length..] {
            [b'\n', ..] => 1,
            [b'\r', b'\n', ..] => 2,
            _ => return None,
        };
        (length > 0).then_some((from + length + line_end - self.at, marker))
    }
}
