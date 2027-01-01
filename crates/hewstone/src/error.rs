//! The text of errors. The name of the file is only put in at the end.

use crate::{
    convert::Stop,
    diagnose::{diagnose, Diagnosis, Diagnostic, Positions, Reader, Span},
    failure::{Failure, Kind},
    tree::{from_zero, MAX_TREE},
    MAX_DEPTH,
};
use alloc::{format, string::String, vec, vec::Vec};
use core::fmt::{self, Write};

/// Why a text has no JSON. Its message is the one of `@cdktf/hcl2json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Between each two of them stands the name of the file.
    pieces: Vec<String>,
}

impl Error {
    /// The message, with a name for the file in front of each place.
    pub fn message(&self, name: &str) -> String {
        self.pieces.join(name)
    }

    pub(crate) fn new(text: &str, why: Result<Failure, Stop>) -> Self {
        let mut message = Message { pieces: vec![String::new()], from_zero: false };
        match why {
            Ok(failure) => message.failure(text, failure),
            Err(Stop::Invalid) => message.invalid(text),
            Err(Stop::Deep(at)) => message.deep(&mut Positions::of(text).reader(text), at),
            Err(Stop::LongNumber(at)) => {
                let positions = Positions::of(text);
                message.place(&mut positions.reader(text), (at, at));
                message.push(": A number in a text or a key would need more than 4096 digits.");
            }
        }
        Self { pieces: message.pieces }
    }

    /// Of several messages only the first one is shown, and how many there are.
    pub(crate) fn in_expression(text: &str, diagnosis: &Diagnosis) -> Self {
        let mut message = Message { pieces: vec![String::new()], from_zero: true };
        if let Some(at) = diagnosis.deep {
            message.deep(&mut diagnosis.positions.reader(text), at);
        } else if let Some(first) = diagnosis.found.first() {
            message.push(&format!("getExpressionAst errors on input string '{text}': "));
            message.diagnostic(
                [&mut diagnosis.positions.reader(text), &mut diagnosis.positions.reader(text)],
                first,
            );
            if diagnosis.found.len() > 1 {
                message.push(&format!(", and {} other diagnostic(s)", diagnosis.found.len() - 1));
            }
            message.push(" ");
        }
        Self { pieces: message.pieces }
    }

    pub(crate) fn large_tree() -> Self {
        let text =
            format!(": The tree of this expression would need more than {} MB.", MAX_TREE >> 20);
        Self { pieces: vec![String::new(), text] }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message("input"))
    }
}

impl core::error::Error for Error {}

struct Message {
    pieces: Vec<String>,
    /// Places are counted as in the trees of expressions.
    from_zero: bool,
}

impl Message {
    fn push(&mut self, text: &str) {
        if let Some(last) = self.pieces.last_mut() {
            last.push_str(text);
        }
    }

    /// `name:1,2-3`, or `name:1,2-3,4` over more than one line.
    fn place(&mut self, reader: &mut Reader, span: Span) {
        let shown = |place| if self.from_zero { from_zero(place) } else { place };
        let (line, column) = shown(reader.at(span.0));
        let (end_line, end_column) = shown(reader.end_of(span));
        let mut text = format!(":{line},{column}-");
        if end_line != line {
            // Writing to a string cannot fail.
            let _ = write!(text, "{end_line},");
        }
        let _ = write!(text, "{end_column}");
        self.pieces.push(text);
    }

    fn deep(&mut self, reader: &mut Reader, at: usize) {
        self.place(reader, (at, at));
        self.push(&format!(": Nested more than {MAX_DEPTH} levels deep."));
    }

    fn invalid(&mut self, text: &str) {
        let diagnosis = diagnose(text);
        if let Some(at) = diagnosis.deep {
            return self.deep(&mut diagnosis.positions.reader(text), at);
        }
        // Lexical errors come first, then the others, each group in the order of the text.
        let mut reader = diagnosis.positions.reader(text);
        let mut other_reader = diagnosis.positions.reader(text);
        self.push("parse config: [");
        for (index, found) in diagnosis.found.iter().enumerate() {
            if index > 0 {
                self.push(" ");
            }
            self.diagnostic([&mut reader, &mut other_reader], found);
        }
        self.push("]");
    }

    /// The second reader is for the other place.
    fn diagnostic(&mut self, [reader, other_reader]: [&mut Reader; 2], found: &Diagnostic) {
        self.place(reader, found.span);
        self.push(": ");
        self.push(&found.summary);
        self.push("; ");
        self.push(&found.detail);
        if let Some((span, after)) = found.other {
            self.place(other_reader, span);
            self.push(after);
        }
    }

    fn failure(&mut self, text: &str, Failure { blocks, kind }: Failure) {
        self.push("convert to HCL: ");
        if kind == Kind::Infinite {
            return self.push("marshal json: json: error calling MarshalJSON for type json.SimpleJSONValue: cannot serialize infinity as JSON");
        }
        self.push("convert file: convert body: ");
        let is_value = matches!(kind, Kind::Operand { .. } | Kind::Null { .. });
        for _ in 0..if is_value { blocks } else { blocks - 1 } {
            self.push("convert block: convert body: ");
        }
        self.push(if is_value { "convert expression: " } else { "convert block: " });
        let positions = Positions::of(text);
        let mut reader = positions.reader(text);
        match kind {
            Kind::Operand { from, to, required } => {
                self.place(&mut reader, (from, to));
                self.push(&format!(": Invalid operand; Unsuitable value for unary operand: {required} required."));
            }
            Kind::Null { from, to } => {
                self.place(&mut reader, (from, to));
                self.push(": Operation failed; Error during operation: argument must not be null.");
            }
            Kind::BelowBlocks(path) => self.push(&format!("Unable to convert Block to JSON: {path}")),
            Kind::AmongLabels(key) => self.push(&format!(
                "invalid HCL detected for \"{key}\" block, cannot have blocks with and without labels"
            )),
            Kind::Infinite => {}
        }
    }
}
