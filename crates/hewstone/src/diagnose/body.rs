//! Attributes and blocks.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser, Span,
};
use alloc::{collections::BTreeMap, format};

const REQUIRED: &str = "Argument or block definition required";
const REQUIRED_HERE: &str = "An argument or block definition is required here.";
const USE_EQUALS: &str = "An argument or block definition is required here. To set an argument, use the equals sign \"=\" to introduce the argument value.";
const INVALID_BLOCK: &str = "Invalid block definition";
const INVALID_SINGLE: &str = "Invalid single-argument block definition";

type Names<'a> = BTreeMap<&'a str, Span>;

impl<'a> Parser<'a> {
    /// Reads items up to and with the closing token.
    /// Whether that token was there.
    pub(super) fn body(&mut self, close: Kind) -> bool {
        let mut names = Names::new();
        loop {
            let token = self.peek();
            match token.kind {
                kind if kind == close => {
                    self.take();
                    return true;
                }
                // The block that is open says it.
                Kind::End => return false,
                Kind::Newline => {
                    self.take();
                }
                Kind::Name => self.item(&mut names),
                kind => {
                    let _ = if kind == Kind::OpenQuote {
                        let detail = "Argument names must not be quoted.";
                        self.first_error(token.span(), "Invalid argument name", detail)
                    } else {
                        self.first_error(token.span(), REQUIRED, REQUIRED_HERE)
                    };
                    self.take();
                    return self.skip_past(close).kind == close;
                }
            }
        }
    }

    fn item(&mut self, names: &mut Names<'a>) {
        let name = self.take();
        let next = self.peek();
        let flow = match next.kind {
            Kind::Equals => self.attribute(name, names),
            Kind::OpenBrace | Kind::OpenQuote | Kind::Name => self.block(name),
            _ => self.error(name.span(), REQUIRED, USE_EQUALS),
        };
        if flow == Flow::Leave {
            self.skip_line();
        }
    }

    fn attribute(&mut self, name: Token, names: &mut Names<'a>) -> Flow {
        self.take();
        let mut flow = self.expression();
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

    /// A block after its type.
    fn block(&mut self, name: Token) -> Flow {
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
                    return Flow::Leave;
                }
            };
            return self.error(token.span(), INVALID_BLOCK, detail);
        };
        let _ = name;
        let flow = self.deeper(|parser| parser.block_content(open));
        if flow == Flow::Leave {
            return flow;
        }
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

    fn unclosed(&mut self, open: Token) {
        if !self.recovering {
            self.note(Diagnostic::new(open.span(), "Unclosed configuration block", "There is no closing brace for this block before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file."));
            self.recovering = true;
        }
    }

    /// What follows the opening brace, with the closing one.
    fn block_content(&mut self, open: Token) -> Flow {
        let first = self.peek();
        match first.kind {
            Kind::Newline | Kind::CloseBrace | Kind::End => {
                if !self.body(Kind::CloseBrace) {
                    self.unclosed(open);
                }
                Flow::Go
            }
            _ => {
                let flow = self.single(open, first);
                if flow == Flow::Leave {
                    self.skip_past(Kind::CloseBrace);
                }
                flow
            }
        }
    }

    /// The only attribute of a block on one line.
    fn single(&mut self, open: Token, name: Token) -> Flow {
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
        if self.expression() == Flow::Leave {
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
                return Flow::Go;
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
