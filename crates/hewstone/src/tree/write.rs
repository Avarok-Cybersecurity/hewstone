//! The tree as JSON.

use super::{places::Places, Id, Kind, Node, Nodes};
use crate::{diagnose::Positions, diagnose::Span, json::push_string};
use alloc::{vec, vec::Vec};

/// Every node has its text and those of its children, so a tree grows with the square of its depth. Engines
/// hold a text of about twice this many bytes.
pub const MAX_TREE: usize = 256 << 20;

pub struct Writer<'a> {
    pub out: &'a mut Vec<u8>,
    pub text: &'a str,
    pub nodes: &'a [Node],
    pub places: Places,
}

/// Writes the tree below a node. False if it has become too large.
pub fn write_tree(
    out: &mut Vec<u8>,
    nodes: &Nodes,
    root: Id,
    text: &str,
    positions: &Positions,
) -> bool {
    let nodes = nodes.0.as_slice();
    let start = out.len();
    let mut writer = Writer { out, text, nodes, places: Places::of(nodes, text, positions) };
    // Nodes whose children are being written, with the number of those that are done.
    let mut open = vec![(root, 0)];
    while let Some((id, done)) = open.last_mut() {
        let node = &nodes[*id];
        match node.children.get(*done) {
            Some(child) => {
                writer.raw(if *done == 0 { "{\"children\":[" } else { "," });
                *done += 1;
                open.push((*child, 0));
            }
            None => {
                writer.raw(if *done == 0 { "{\"children\":[]" } else { "]" });
                writer.node(node);
                open.pop();
            }
        }
        if writer.out.len() - start > MAX_TREE {
            return false;
        }
    }
    true
}

impl Writer<'_> {
    pub fn raw(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
    }

    /// What follows the children of a node.
    fn node(&mut self, node: &Node) {
        let name = match &node.kind {
            Kind::Literal(_) => "literalValue",
            Kind::Names(_) => "scopeTraversal",
            Kind::Steps(_) => "relativeTraversal",
            Kind::Index => "index",
            Kind::Splat(_) => "splat",
            Kind::Call(_) => "function",
            Kind::Sign(_) => "unaryOp",
            Kind::Operation(_) => "binaryOp",
            Kind::Conditional => "conditional",
            Kind::Tuple => "tuple",
            Kind::Object => "object",
            Kind::For(_) => "for",
            Kind::Template => "template",
            Kind::Wrap => "templateWrap",
            Kind::Join => "templateJoin",
            Kind::Item { .. } | Kind::Group => "",
        };
        self.raw(",\"type\":\"");
        self.raw(name);
        self.raw("\"");
        if !name.is_empty() {
            self.raw(",\"meta\":{");
            self.meta(node);
            self.raw("}");
        }
        self.raw(",\"range\":");
        self.places.push(self.out, node.range);
        self.raw("}");
    }

    /// The name of a field, whose value is to follow.
    pub fn field(&mut self, name: &str) {
        if self.out.last() != Some(&b'{') {
            self.raw(",");
        }
        self.raw("\"");
        self.raw(name);
        self.raw("\":");
    }

    pub fn word(&mut self, name: &str, word: &str) {
        self.field(name);
        push_string(self.out, word.as_bytes());
    }

    pub fn flag(&mut self, name: &str, value: bool) {
        self.field(name);
        self.raw(if value { "true" } else { "false" });
    }

    pub fn source(&mut self, name: &str, span: Span) {
        self.word(name, &self.text[span.0..span.1]);
    }

    pub fn range(&mut self, name: &str, span: Span) {
        self.field(name);
        self.places.push(self.out, span);
    }
}
