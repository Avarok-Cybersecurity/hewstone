//! Says what is wrong with a text that is not valid: reads it again, token by token, with the rules for
//! going on after an error. Nothing is converted here.
//!
//! After the first serious error most messages would only be consequences of it. So each message is either
//! shown always or only as long as no serious error was found; see `docs/spec/04-errors.md`.

mod body;
mod call;
mod collection;
mod directive;
mod expression;
mod lexer;
mod lexical;
mod position;
mod recovery;
mod signs;
mod template;
mod text;
mod token;

pub use position::{Positions, Reader};

use crate::{unicode::Unicode, MAX_DEPTH};
use alloc::{borrow::Cow, vec::Vec};
use token::{Kind, Token};

/// A place in the text, as offsets in bytes.
pub type Span = (usize, usize);

/// One thing that is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub summary: Cow<'static, str>,
    pub detail: Cow<'static, str>,
    /// Another place that the detail names, and the text after it.
    pub other: Option<(Span, &'static str)>,
}

impl Diagnostic {
    fn new(
        span: Span,
        summary: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self { span, summary: summary.into(), detail: detail.into(), other: None }
    }
}

/// Whether the construct that was read has to be left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
enum Flow {
    Go,
    Leave,
}

struct Parser<'a> {
    text: &'a str,
    tokens: &'a [Token],
    at: usize,
    /// Line ends are white space here.
    free: bool,
    /// A serious error was found; most messages are no longer shown.
    recovering: bool,
    depth: usize,
    /// Where the expression ends that was read last.
    value_end: usize,
    /// Where the nesting became too deep.
    deep: Option<usize>,
    found: Vec<Diagnostic>,
}

/// What was found in a text, in the order of the messages.
pub struct Diagnosis {
    pub found: Vec<Diagnostic>,
    /// Where something is nested too deeply.
    pub deep: Option<usize>,
    pub positions: Positions,
}

pub fn diagnose(text: &str) -> Diagnosis {
    let unicode = Unicode::default();
    let tokens = token::tokens(text, &unicode);
    let found = lexical::check(text, &tokens);
    let mut parser = Parser {
        text,
        tokens: &tokens,
        at: 0,
        free: false,
        recovering: false,
        depth: 0,
        value_end: 0,
        deep: None,
        found,
    };
    let _ = parser.body(Kind::End);
    let Parser { found, deep, .. } = parser;
    Diagnosis { found, deep, positions: Positions::new(tokens, unicode) }
}

impl<'a> Parser<'a> {
    /// The next token. It stays the next one.
    fn peek(&mut self) -> Token {
        while self.free && self.tokens[self.at].kind == Kind::Newline {
            self.at += 1;
        }
        self.tokens[self.at]
    }

    fn take(&mut self) -> Token {
        let token = self.peek();
        if token.kind != Kind::End {
            self.at += 1;
            self.value_end = token.to;
        }
        token
    }

    /// Takes the next token if it is of this kind.
    fn accept(&mut self, kind: Kind) -> Option<Token> {
        (self.peek().kind == kind).then(|| self.take())
    }

    fn text_of(&self, token: Token) -> &'a str {
        &self.text[token.from..token.to]
    }

    /// Takes this word if it is next.
    fn word(&mut self, word: &str) -> bool {
        let token = self.peek();
        let found = token.kind == Kind::Name && self.text_of(token) == word;
        if found {
            self.take();
        }
        found
    }

    /// Reads something in which line ends do, or do not, count as white space.
    fn with_lines<T>(&mut self, free: bool, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = core::mem::replace(&mut self.free, free);
        let result = read(self);
        self.free = before;
        result
    }

    /// Goes one level down for `read`. Too deep, everything is left.
    fn deeper(&mut self, read: impl FnOnce(&mut Self) -> Flow) -> Flow {
        if self.depth == MAX_DEPTH {
            self.deep.get_or_insert(self.tokens[self.at].from);
            self.at = self.tokens.len() - 1;
        }
        if self.deep.is_some() {
            return Flow::Leave;
        }
        self.depth += 1;
        let flow = read(self);
        self.depth -= 1;
        flow
    }

    /// A message that says the same whatever else is wrong, and does not disturb what follows.
    fn note(&mut self, diagnostic: Diagnostic) {
        self.found.push(diagnostic);
    }

    /// A serious error that is always shown.
    fn error(
        &mut self,
        span: Span,
        summary: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Flow {
        self.found.push(Diagnostic::new(span, summary, detail));
        self.recovering = true;
        Flow::Leave
    }

    /// A serious error that is only shown as the first one.
    fn first_error(
        &mut self,
        span: Span,
        summary: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Flow {
        if self.recovering {
            return Flow::Go;
        }
        self.error(span, summary, detail)
    }
}

impl Token {
    fn span(self) -> Span {
        (self.from, self.to)
    }
}
