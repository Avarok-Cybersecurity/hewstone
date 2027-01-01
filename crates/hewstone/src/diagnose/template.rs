//! Strings, heredocs and labels.

use super::{
    token::{Kind, Token},
    Diagnostic, Flow, Parser,
};
use crate::convert::quoted::escape;
use alloc::{format, string::String};

const ESCAPE: &str = "Invalid escape sequence";
const EXTRA: &str = "Expected a closing brace to end the interpolation expression, but found extra characters.\n\nThis can happen when you include interpolation syntax for another language, such as shell scripting, but forget to escape the interpolation start token. If this is an embedded sequence for another language, escape it by starting with \"$${\" instead of just \"${\".";
const EXTRA_COLON: &str = "Template interpolation doesn't expect a colon at this location. Did you intend this to be a literal sequence to be processed as part of another language? If so, you can escape it by starting with \"$${\" instead of just \"${\".";

impl Parser<'_> {
    /// A template after its opening token, with the closing one.
    pub(super) fn template(&mut self, open: Kind) -> Flow {
        let free = core::mem::replace(&mut self.free, false);
        let mut markers = alloc::vec::Vec::new();
        let mut flow = Flow::Go;
        let first = self.at;
        let end = loop {
            let token = self.take();
            let part = match token.kind {
                Kind::Plain => Flow::Go,
                Kind::Quoted => {
                    self.escapes(token);
                    Flow::Go
                }
                Kind::Interpolation => self.interpolation(self.tokens[first], open),
                Kind::Directive => self.directive(token, &mut markers),
                Kind::CloseQuote | Kind::CloseHeredoc => break token,
                _ => {
                    let part = self.first_error(
                        token.span(),
                        "Unterminated template string",
                        "No closing marker was found for the string.",
                    );
                    flow = if part == Flow::Leave { part } else { flow };
                    break self.skip_past(if open == Kind::OpenQuote {
                        Kind::CloseQuote
                    } else {
                        Kind::CloseHeredoc
                    });
                }
            };
            if part == Flow::Leave {
                flow = part;
            }
        };
        self.free = free;
        if self.deep.is_none() {
            self.check_markers(markers, end);
        }
        flow
    }

    /// An interpolation after its `${`. `first` is the first token of the template.
    fn interpolation(&mut self, first: Token, template: Kind) -> Flow {
        let mut flow = self.with_lines(true, Self::expression);
        if flow == Flow::Go {
            let next = self.with_lines(true, Self::peek);
            let where_to = match next.kind {
                Kind::EndSequence => {
                    self.take();
                    return Flow::Go;
                }
                // The quote that was meant to end the string.
                Kind::OpenQuote if template == Kind::OpenQuote => "the quoted template",
                Kind::End => "the file",
                _ => "",
            };
            flow = if where_to.is_empty() {
                let detail = if next.kind == Kind::Colon { EXTRA_COLON } else { EXTRA };
                self.first_error(
                    next.span(),
                    "Extra characters after interpolation expression",
                    detail,
                )
            } else {
                self.first_error(first.span(), "Unclosed template interpolation sequence", format!("There is no closing brace for this interpolation sequence before the end of {where_to}. This might be caused by incorrect nesting inside the given expression."))
            };
        }
        self.skip_past(Kind::EndSequence);
        flow
    }

    fn escapes(&mut self, token: Token) {
        let text = self.text_of(token);
        let mut at = 0;
        while let Some(next) = text[at..].find('\\') {
            at += next;
            let rest = &text[at..];
            let length = match escape(rest) {
                Some((_, length)) => length,
                None => {
                    let (length, detail) = wrong_escape(rest);
                    self.note(Diagnostic::new(
                        (token.from + at, token.from + at + length),
                        ESCAPE,
                        detail,
                    ));
                    length
                }
            };
            at += length;
        }
    }

    /// A label after its opening quote.
    pub(super) fn label(&mut self) {
        loop {
            let token = self.take();
            match token.kind {
                Kind::CloseQuote => return,
                Kind::Quoted => self.escapes(token),
                Kind::Interpolation | Kind::Directive => {
                    let sign = &self.text[token.from..=token.from];
                    let _ = self.error(token.span(), "Invalid string literal", format!("Template sequences are not allowed in this string. To include a literal \"{sign}\", double it (as \"{sign}{sign}\") to escape it."));
                    self.skip_past(Kind::EndSequence);
                }
                Kind::End => {
                    self.note(Diagnostic::new(
                        token.span(),
                        "Unterminated string literal",
                        "Unable to find the closing quote mark before the end of the file.",
                    ));
                    return;
                }
                _ => {
                    let _ = self.error(
                        token.span(),
                        "Invalid string literal",
                        "This item is not valid in a string literal.",
                    );
                    self.skip_past(Kind::CloseQuote);
                    return;
                }
            }
        }
    }
}

/// A character as messages show it: control characters and spaces of other kinds as an escape sequence.
fn visible(character: char) -> String {
    let code = u32::from(character);
    match character {
        '\u{7}' => "\\a".into(),
        '\u{8}' => "\\b".into(),
        '\t' => "\\t".into(),
        '\u{b}' => "\\v".into(),
        '\u{c}' => "\\f".into(),
        '\0'..='\u{1f}' | '\u{7f}' => format!("\\x{code:02x}"),
        '\u{80}'..='\u{a0}'
        | '\u{ad}'
        | '\u{2000}'..='\u{200f}'
        | '\u{2028}'..='\u{202f}'
        | '\u{205f}'..='\u{206f}'
        | '\u{3000}'
        | '\u{e000}'..='\u{f8ff}'
        | '\u{feff}' => format!("\\u{code:04x}"),
        _ => character.into(),
    }
}

/// The length of an escape sequence that means nothing, and what is wrong with it.
fn wrong_escape(text: &str) -> (usize, String) {
    let selector = text[1..].chars().next().unwrap_or('\\');
    let (digits, number) = match selector {
        'u' => (4, "four"),
        'U' => (8, "eight"),
        _ => {
            let shown = visible(selector);
            let detail = format!("The symbol \"{shown}\" is not a valid escape sequence selector.");
            return (1 + selector.len_utf8(), detail);
        }
    };
    let found = text[2..].bytes().take(digits).take_while(u8::is_ascii_hexdigit).count();
    let detail = match u32::from_str_radix(&text[2..2 + found], 16) {
        Ok(code) if found == digits => format!("Cannot encode character U+{code:04x} in UTF-8."),
        _ => format!(
            "The \\{selector} escape sequence must be followed by {number} hexadecimal digits."
        ),
    };
    (2 + found, detail)
}
