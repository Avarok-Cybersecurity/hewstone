//! Valid configurations that have no JSON.

use alloc::string::String;

/// The first value or block that cannot be converted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// How many blocks it is inside of.
    pub blocks: usize,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `-true` or `!1`: the operand has the wrong type. Where it is, and what was asked for.
    Operand { from: usize, to: usize, required: &'static str },
    /// `-null` or `!null`. Where the whole expression is.
    Null { from: usize, to: usize },
    /// A number is so large that JSON has no form for it. Found only after everything else.
    Infinite,
    /// A block has labels below a place where blocks already ended: its type and labels, with dots.
    BelowBlocks(String),
    /// A block ends where others have labels: its last key.
    AmongLabels(String),
}
