//! Attributes and blocks.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use alloc::{collections::BTreeMap, format, vec::Vec};

pub const REQUIRED: &str = "Argument or block definition required";
pub const REQUIRED_HERE: &str = "An argument or block definition is required here.";
pub const USE_EQUALS: &str = "An argument or block definition is required here. To set an argument, use the equals sign \"=\" to introduce the argument value.";
const INVALID_BLOCK: &str = "Invalid block definition";

/// The items of a file or a block that are being read.
struct Body<'a> {
    /// The arguments, with the places where they were set first.
    names: BTreeMap<&'a str, Span>,
    /// The brace before it, or nothing for the file.
    open: Option<Token>,
}

/// Why reading the items stopped.
enum Stop {
    /// A block was opened.
    Block(Token),
    /// The end of the body. Whether its closing token was there.
    End(bool),
}

impl<'a> Parser<'a> {
    pub(super) fn file(&mut self) {
        let mut outer = Vec::new();
        let mut body = Body { names: BTreeMap::new(), open: None };
        loop {
            match self.items(&mut body) {
                Stop::Block(open) => {
                    let inner = Body { names: BTreeMap::new(), open: Some(open) };
                    outer.push(core::mem::replace(&mut body, inner));
                }
                Stop::End(closed) => {
                    if let (Some(open), false) = (body.open, closed) {
                        self.unclosed(open);
                    }
                    let Some(next) = outer.pop() else { return };
                    body = next;
                    self.depth -= 1;
                    if self.after_block() == Flow::Leave {
                        self.skip_line();
                    }
                }
            }
        }
    }

    /// Reads items up to the next block over more than one line, or up to and with the closing token.
    fn items(&mut self, body: &mut Body<'a>) -> Stop {
        let close = if body.open.is_some() { Kind::CloseBrace } else { Kind::End };
        loop {
            let token = self.peek();
            match token.kind {
                kind if kind == close => {
                    self.take();
                    return Stop::End(true);
                }
                // The block that is open says it.
                Kind::End => return Stop::End(false),
                Kind::Newline => {
                    self.take();
                }
                Kind::Name => {
                    if let Some(open) = self.item(&mut body.names) {
                        return Stop::Block(open);
                    }
                }
                kind => {
                    let _ = if kind == Kind::OpenQuote {
                        let detail = "Argument names must not be quoted.";
                        self.first_error(token.span(), "Invalid argument name", detail)
                    } else {
                        self.first_error(token.span(), REQUIRED, REQUIRED_HERE)
                    };
                    self.take();
                    return Stop::End(self.skip_past(close).kind == close);
                }
            }
        }
    }

    /// Reads an item. Of a block over more than one line only the opening brace, which is returned.
    fn item(&mut self, names: &mut BTreeMap<&'a str, Span>) -> Option<Token> {
        let name = self.take();
        let next = self.peek();
        let flow = match next.kind {
            Kind::Equals => self.attribute(name, names),
            Kind::OpenBrace | Kind::OpenQuote | Kind::Name => match self.block() {
                Ok(open) => return Some(open),
                Err(flow) => flow,
            },
            _ => self.error(name.span(), REQUIRED, USE_EQUALS),
        };
        if flow == Flow::Leave {
            self.skip_line();
        }
        None
    }

    fn attribute(&mut self, name: Token, names: &mut BTreeMap<&'a str, Span>) -> Flow {
        self.take();
        let mut flow = self.value_of_attribute();
        let next = self.peek();
        if flow == Flow::Go {
            flow = match next.kind {
                Kind::Newline => {
                    self.take();
                    Flow::Go
                }
                Kind::End => Flow::Go,
                kind => {
                    let _ = if kind == Kind::Comma {
                        self.first_error(next.span(), "Unexpected comma after argument", "Argument definitions must be separated by newlines, not commas. An argument definition must end with a newline.")
                    } else {
                        self.first_error(
                            next.span(),
                            "Missing newline after argument",
                            "An argument definition must end with a newline.",
                        )
                    };
                    Flow::Leave
                }
            };
        }
        let text = self.text_of(name);
        if let Some(first) = names.get(text) {
            self.note(Diagnostic {
                other: Some((*first, ". Each argument may be set only once.")),
                ..Diagnostic::new(
                    name.span(),
                    "Attribute redefined",
                    format!("The argument \"{text}\" was already set at "),
                )
            });
        } else {
            names.insert(text, name.span());
        }
        flow
    }

    /// A block after its type. Returns the brace if it goes over more than one line.
    fn block(&mut self) -> Result<Token, Flow> {
        let open = loop {
            let token = self.peek();
            let detail = match token.kind {
                Kind::OpenBrace => break self.take(),
                Kind::Name => {
                    self.take();
                    continue;
                }
                Kind::OpenQuote => {
                    self.take();
                    self.label();
                    continue;
                }
                Kind::Newline => "A block definition must have block content delimited by \"{\" and \"}\", starting on the same line as the block header.",
                Kind::Equals => "The equals sign \"=\" indicates an argument definition, and must not be used when defining a block.",
                _ => {
                    let _ = self.first_error(token.span(), INVALID_BLOCK, "Either a quoted string block label or an opening brace (\"{\") is expected here.");
                    return Err(Flow::Leave);
                }
            };
            return Err(self.error(token.span(), INVALID_BLOCK, detail));
        };
        if !self.go_down() {
            return Err(Flow::Leave);
        }
        let first = self.peek();
        if matches!(first.kind, Kind::Newline | Kind::CloseBrace | Kind::End) {
            return Ok(open);
        }
        let flow = self.single(open, first);
        self.depth -= 1;
        if flow == Flow::Leave {
            self.skip_past(Kind::CloseBrace);
            return Err(flow);
        }
        Err(self.after_block())
    }

    fn after_block(&mut self) -> Flow {
        let next = self.peek();
        match next.kind {
            Kind::Newline => {
                self.take();
                Flow::Go
            }
            Kind::End => Flow::Go,
            _ => {
                let _ = self.first_error(
                    next.span(),
                    "Missing newline after block definition",
                    "A block definition must end with a newline.",
                );
                Flow::Leave
            }
        }
    }

    pub(super) fn value_of_attribute(&mut self) -> Flow {
        let (flow, _) = self.expression();
        self.nodes.clear();
        flow
    }

    pub(super) fn unclosed(&mut self, open: Token) {
        if !self.recovering {
            self.note(Diagnostic::new(open.span(), "Unclosed configuration block", "There is no closing brace for this block before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file."));
            self.recovering = true;
        }
    }
}
