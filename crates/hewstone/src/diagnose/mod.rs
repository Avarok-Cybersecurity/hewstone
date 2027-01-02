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
mod label;
mod lexer;
mod lexical;
mod loops;
mod position;
mod recovery;
mod signs;
mod single;
mod steps;
mod template;
mod term;
mod text;
mod token;
mod value;

pub use position::{Positions, Reader};

use crate::{
    tree::{Id, Nodes},
    unicode::Unicode,
};
use alloc::{borrow::Cow, vec::Vec};
use expression::{Expression, Waiting};
use steps::Frame;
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
    unicode: &'a Unicode,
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
    /// What is open and waits for an expression, with the expressions that these belong to.
    frames: Vec<(Frame<'a>, Expression)>,
    /// Signs and operators that wait for the value after them.
    waiting: Vec<Waiting>,
    /// What stands before each splat that is open, and its marker.
    splats: Vec<(Id, Span)>,
    nodes: Nodes,
}

/// What was found in a text, in the order of the messages.
pub struct Diagnosis {
    pub found: Vec<Diagnostic>,
    /// Where something is nested too deeply.
    pub deep: Option<usize>,
    pub positions: Positions,
}

impl Diagnosis {
    pub fn is_fine(&self) -> bool {
        self.found.is_empty() && self.deep.is_none()
    }
}

pub fn diagnose(text: &str) -> Diagnosis {
    let unicode = Unicode::default();
    let tokens = token::tokens(text, &unicode);
    let mut parser = Parser::new(text, &tokens, &unicode);
    parser.file();
    let Parser { found, deep, .. } = parser;
    Diagnosis { found, deep, positions: Positions::new(tokens, unicode) }
}

/// Reads a text that is one expression. Without errors there is a tree, with its last node on top.
pub fn read_expression(text: &str) -> (Diagnosis, Nodes, Id) {
    let unicode = Unicode::default();
    let tokens = token::tokens(text, &unicode);
    let mut parser = Parser::new(text, &tokens, &unicode);
    parser.free = true;
    let (_, root) = parser.expression();
    let next = parser.peek();
    if next.kind != Kind::End {
        let _ = parser.first_error(
            next.span(),
            "Extra characters after expression",
            "An expression was successfully parsed, but extra characters were found after it.",
        );
    }
    let Parser { found, deep, nodes, .. } = parser;
    (Diagnosis { found, deep, positions: Positions::new(tokens, unicode) }, nodes, root)
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, tokens: &'a [Token], unicode: &'a Unicode) -> Self {
        Self {
            text,
            unicode,
            tokens,
            at: 0,
            free: false,
            recovering: false,
            depth: 0,
            value_end: 0,
            deep: None,
            found: lexical::check(text, tokens),
            frames: Vec::new(),
            waiting: Vec::new(),
            splats: Vec::new(),
            nodes: Nodes::new(),
        }
    }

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
