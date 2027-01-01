//! The text of errors. The name of the file is only put in at the end.

use crate::{
    convert::Stop,
    diagnose::{diagnose, Positions, Reader, Span},
    failure::{Failure, Kind},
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
        let mut message = Message { pieces: vec![String::new()] };
        match why {
            Ok(failure) => message.failure(text, failure),
            Err(Stop::Invalid) => message.invalid(text),
            Err(Stop::Deep(at)) => message.deep(text, at),
            Err(Stop::LongNumber(at)) => {
                let positions = Positions::of(text);
                message.place(&mut positions.reader(text), (at, at));
                message.push(": A number in a text or a key would need more than 4096 digits.");
            }
        }
        Self { pieces: message.pieces }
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
}

impl Message {
    fn push(&mut self, text: &str) {
        if let Some(last) = self.pieces.last_mut() {
            last.push_str(text);
        }
    }

    /// `name:1,2-3`, or `name:1,2-3,4` over more than one line.
    fn place(&mut self, reader: &mut Reader, (from, to): Span) {
        let (line, column) = reader.at(from);
        let (end_line, end_column) = reader.at(to);
        let mut text = format!(":{line},{column}-");
        if end_line != line {
            // Writing to a string cannot fail.
            let _ = write!(text, "{end_line},");
        }
        let _ = write!(text, "{end_column}");
        self.pieces.push(text);
    }

    fn deep(&mut self, text: &str, at: usize) {
        let positions = Positions::of(text);
        self.place(&mut positions.reader(text), (at, at));
        self.push(&format!(": Nested more than {MAX_DEPTH} levels deep."));
    }

    fn invalid(&mut self, text: &str) {
        let diagnosis = diagnose(text);
        if let Some(at) = diagnosis.deep {
            return self.deep(text, at);
        }
        // Lexical errors come first, then the others, each group in the order of the text.
        let mut reader = diagnosis.positions.reader(text);
        let mut other_reader = diagnosis.positions.reader(text);
        self.push("parse config: [");
        for (index, found) in diagnosis.found.iter().enumerate() {
            if index > 0 {
                self.push(" ");
            }
            self.place(&mut reader, found.span);
            self.push(": ");
            self.push(&found.summary);
            self.push("; ");
            self.push(&found.detail);
            if let Some((span, after)) = found.other {
                self.place(&mut other_reader, span);
                self.push(after);
            }
        }
        self.push("]");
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
