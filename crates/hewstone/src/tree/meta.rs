//! The `meta` of each kind of node.

use super::{segment, write::Writer, Id, Kind, Node, Segment, Step};
use crate::{diagnose::Span, json::push_string};
use alloc::{collections::BTreeMap, vec::Vec};

impl Writer<'_> {
    /// The fields of `meta`, in the order of their names.
    pub fn meta(&mut self, node: &Node) {
        let span = |index: usize| {
            node.children.get(index).map_or((0, 0), |child: &Id| self.nodes[*child].span)
        };
        match &node.kind {
            Kind::Literal(kind) => self.word("type", kind),
            Kind::Names(steps) => self.steps(steps, None),
            Kind::Steps(steps) => self.steps(steps, Some(span(0))),
            Kind::Index => {
                let (collection, key) = (span(0), span(1));
                self.source("collectionExpression", collection);
                self.source("keyExpression", key);
            }
            Kind::Splat(marker) => {
                let (source, each) = (span(0), span(1));
                self.source("anonSymbolExpression", *marker);
                self.source("eachExpression", each);
                self.range("markerRange", *marker);
                self.source("sourceExpression", source);
            }
            Kind::Call(call) => {
                self.field("argsRanges");
                self.raw("[");
                for (index, argument) in node.children.iter().enumerate() {
                    self.raw(if index > 0 { "," } else { "" });
                    self.places.push(self.out, self.nodes[*argument].span);
                }
                self.raw("]");
                self.range("closeParenRange", call.close);
                self.flag("expandedFinalArgument", call.expanded);
                let words: Vec<&str> =
                    call.words.iter().map(|word| &self.text[word.0..word.1]).collect();
                self.word("name", &words.join("::"));
                self.range("nameRange", call.name);
                self.range("openParenRange", call.open);
            }
            Kind::Sign(sign) => {
                self.word("operator", sign.name);
                self.word("returnType", sign.returns);
                self.range("symbolRange", node.range);
            }
            Kind::Operation(operator) => {
                let (left, right) = (span(0), span(1));
                self.source("lhsExpression", left);
                self.word("operator", operator.name);
                self.word("returnType", operator.returns);
                self.source("rhsExpression", right);
            }
            Kind::Conditional => {
                let (condition, yes, no) = (span(0), span(1), span(2));
                self.source("conditionExpression", condition);
                self.source("falseExpression", no);
                self.source("trueExpression", yes);
            }
            Kind::Object => self.items(node),
            Kind::For(part) => {
                let collection = span(0);
                let (key, value) = (span(1), span(1 + usize::from(part.with_key)));
                let condition = span(2 + usize::from(part.with_key));
                self.range("closeRange", part.close);
                self.source("closeRangeValue", part.close);
                self.source("collectionExpression", collection);
                if part.with_condition {
                    self.source("conditionalExpression", condition);
                }
                self.flag("groupedValue", part.grouped);
                if part.with_key {
                    self.source("keyExpression", key);
                }
                self.source("keyVar", part.key.unwrap_or_default());
                self.range("openRange", part.open);
                self.source("openRangeValue", part.open);
                self.source("valVar", part.value);
                self.source("value", node.span);
                return self.source("valueExpression", value);
            }
            Kind::Item { .. }
            | Kind::Tuple
            | Kind::Template
            | Kind::Wrap
            | Kind::Join
            | Kind::Group => {}
        }
        self.source("value", node.span);
        if matches!(node.kind, Kind::Sign(_)) {
            self.source("valueExpression", self.nodes[node.children[0]].span);
        }
    }

    fn steps(&mut self, steps: &[Step], source: Option<Span>) {
        self.field("fullAccessor");
        self.raw("\"");
        self.out.extend(segment::accessor(self.text, steps));
        self.raw("\"");
        if let Some(source) = source {
            self.source("sourceExpression", source);
        }
        self.field("traversal");
        for (index, step) in steps.iter().enumerate() {
            let is_name = matches!(step.segment, Segment::Name(_));
            self.raw(if index > 0 { ",{" } else { "[{" });
            self.word("type", if is_name { "nameTraversal" } else { "indexTraversal" });
            if let Some(found) = segment::segment(self.text, step) {
                self.field("segment");
                self.raw("\"");
                self.out.extend(found);
                self.raw("\"");
            }
            self.range("range", step.span);
            self.raw("}");
        }
        self.raw("]");
    }

    /// The items of an object by the texts of their keys; of two equal keys the last one stays.
    fn items(&mut self, node: &Node) {
        let text = |id: &Id| {
            let (from, to) = self.nodes[*id].span;
            &self.text[from..to]
        };
        let pairs = node.children.chunks_exact(2);
        let items: BTreeMap<&str, &str> =
            pairs.map(|pair| (text(&pair[0]), text(&pair[1]))).collect();
        self.field("items");
        self.raw("{");
        for (key, value) in items {
            self.word_of_text(key, value);
        }
        self.raw("}");
    }

    fn word_of_text(&mut self, key: &str, value: &str) {
        if self.out.last() != Some(&b'{') {
            self.raw(",");
        }
        push_string(self.out, key.as_bytes());
        self.raw(":");
        push_string(self.out, value.as_bytes());
    }
}
