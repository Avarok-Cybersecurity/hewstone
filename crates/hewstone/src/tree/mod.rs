//! The tree of an expression. The reader in `diagnose` makes the nodes, each after the nodes inside it, and
//! they lie in one list, so that no depth needs calls inside calls. `docs/spec/07-expression-functions.md`
//! says what the nodes are.

mod build;
mod meta;
mod pieces;
mod places;
mod references;
mod segment;
mod write;

pub use pieces::{build as build_template, Piece};
pub use places::from_zero;
pub use references::write_references;
pub use write::{write_tree, MAX_TREE};

use crate::diagnose::Span;
use alloc::{boxed::Box, vec::Vec};

/// The place of a node in the list.
pub type Id = usize;

/// What stands for an expression with an error, which has no tree.
pub const NO_NODE: Id = 0;

pub struct Node {
    pub kind: Kind,
    /// The text that it was made from.
    pub span: Span,
    /// What its `range` says, which is often only the start of it.
    pub range: Span,
    pub children: Vec<Id>,
}

pub enum Kind {
    /// With its type: `number`, `bool`, `dynamic` or `string`.
    Literal(&'static str),
    /// A name with the fixed steps after it.
    Names(Vec<Step>),
    /// Fixed steps after its child.
    Steps(Vec<Step>),
    Index,
    /// With its marker.
    Splat(Span),
    /// What a splat puts in the place of each item. After `.*` the steps that follow begin at their own place.
    Item {
        full: bool,
    },
    Call(Box<Call>),
    Sign(&'static Sign),
    Operation(&'static Operator),
    Conditional,
    Tuple,
    Object,
    For(Box<For>),
    Template,
    Wrap,
    Join,
    /// Parentheses, or the key of an object.
    Group,
}

pub struct Step {
    /// With the dot or the brackets.
    pub span: Span,
    pub segment: Segment,
}

#[derive(Clone, Copy)]
pub enum Segment {
    Name(Span),
    Number(Span),
    /// A string or a heredoc.
    Text(Span),
    /// `true`, `false` and `null`.
    Nothing,
}

pub struct Call {
    /// From the first to the last word of the name, and each of them.
    pub name: Span,
    pub words: Vec<Span>,
    pub open: Span,
    pub close: Span,
    pub expanded: bool,
}

pub struct For {
    pub open: Span,
    pub close: Span,
    pub key: Option<Span>,
    pub value: Span,
    pub grouped: bool,
    pub with_key: bool,
    pub with_condition: bool,
}

pub struct Sign {
    pub name: &'static str,
    pub returns: &'static str,
}

pub struct Operator {
    text: &'static str,
    pub name: &'static str,
    pub returns: &'static str,
    /// The higher, the tighter it binds.
    pub level: u8,
}

pub static NEGATE: Sign = Sign { name: "negate", returns: "number" };
pub static NOT: Sign = Sign { name: "logicalNot", returns: "bool" };

const fn operator(
    text: &'static str,
    name: &'static str,
    returns: &'static str,
    level: u8,
) -> Operator {
    Operator { text, name, returns, level }
}

static OPERATORS: [Operator; 13] = [
    operator("||", "logicalOr", "bool", 1),
    operator("&&", "logicalAnd", "bool", 2),
    operator("==", "equal", "bool", 3),
    operator("!=", "notEqual", "bool", 3),
    operator("<", "lessThan", "bool", 4),
    operator("<=", "lessThanOrEqual", "bool", 4),
    operator(">", "greaterThan", "bool", 4),
    operator(">=", "greaterThanOrEqual", "bool", 4),
    operator("+", "add", "number", 5),
    operator("-", "subtract", "number", 5),
    operator("*", "multiply", "number", 6),
    operator("/", "divide", "number", 6),
    operator("%", "modulo", "number", 6),
];

impl Operator {
    pub fn of(text: &str) -> Option<&'static Self> {
        OPERATORS.iter().find(|operator| operator.text == text)
    }
}

/// The nodes of an expression.
pub struct Nodes(pub Vec<Node>);
