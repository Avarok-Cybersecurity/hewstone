//! Characters that are wrong wherever they stand. They are reported before everything else.

use super::{
    token::{Kind, Token},
    Diagnostic,
};
use alloc::{format, vec::Vec};

const INVALID: &str = "Invalid character";
const UNSUPPORTED: &str = "Unsupported operator";

/// How many of each kind were found. Only some of them are shown.
#[derive(Default)]
struct Counts {
    semicolons: usize,
    backticks: usize,
    quotes: usize,
    bitwise: usize,
}

pub fn check(text: &str, tokens: &[Token]) -> Vec<Diagnostic> {
    let mut counts = Counts::default();
    let count = |number: &mut usize| {
        *number += 1;
        *number
    };
    let mut found = Vec::new();
    for token in tokens {
        let (shown, summary, detail) = match token.kind {
            Kind::Semicolon => (
                count(&mut counts.semicolons) == 1,
                INVALID,
                "The \";\" character is not valid. Use newlines to separate arguments and blocks, and commas to separate items in collection values.",
            ),
            Kind::Backtick => (
                matches!(count(&mut counts.backticks), 1 | 3),
                INVALID,
                "The \"`\" character is not valid. To create a multi-line string, use the \"heredoc\" syntax, like \"<<EOT\".",
            ),
            Kind::SingleQuote => (
                matches!(count(&mut counts.quotes), 1 | 3),
                INVALID,
                "Single quotes are not valid. Use double quotes (\") to enclose strings.",
            ),
            Kind::Bitwise => {
                let meant = match &text[token.from..token.to] {
                    "&" => " Did you mean boolean AND (\"&&\")?",
                    "|" => " Did you mean boolean OR (\"||\")?",
                    "~" => " Did you mean boolean NOT (\"!\")?",
                    _ => "",
                };
                if count(&mut counts.bitwise) <= 4 {
                    let detail = format!("Bitwise operators are not supported.{meant}");
                    found.push(Diagnostic::new(token.span(), UNSUPPORTED, detail));
                }
                continue;
            }
            Kind::QuotedNewline => (
                true,
                "Invalid multi-line string",
                "Quoted strings may not be split over multiple lines. To produce a multi-line string, either use the \\n escape to represent a newline character or use the \"heredoc\" multi-line template syntax.",
            ),
            Kind::Unknown if matches!(&text[token.from..token.to], "\u{201c}" | "\u{201d}") => (
                true,
                INVALID,
                "\"Curly quotes\" are not valid here. These can sometimes be inadvertently introduced when sharing code via documents or discussion forums. It might help to replace the character with a \"straight quote\".",
            ),
            Kind::Unknown => (true, INVALID, "This character is not used within the language."),
            _ => continue,
        };
        if shown {
            found.push(Diagnostic::new(token.span(), summary, detail));
        }
    }
    found
}
