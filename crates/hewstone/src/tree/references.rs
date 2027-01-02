//! The references in an expression: names with their steps that no `for` around them introduces.

use super::{segment::segment, For, Id, Kind, Node, Nodes, Segment, Step};
use crate::diagnose::Span;
use alloc::{collections::BTreeMap, format, vec, vec::Vec};

/// Writes the references as JSON, in the order of the tree.
pub fn write_references(out: &mut Vec<u8>, nodes: &Nodes, root: Id, text: &str) {
    let word = |(from, to): Span| &text[from..to];
    // How many `for` around the current node introduce a name.
    let mut local: BTreeMap<&str, usize> = BTreeMap::new();
    let mut open = vec![(root, 0)];
    out.push(b'[');
    while let Some((id, done)) = open.last_mut() {
        let node = &nodes.0[*id];
        let names = match &node.kind {
            Kind::For(part) => [part.key, Some(part.value)],
            _ => [None, None],
        };
        let names = names.into_iter().flatten().map(word);
        if *done == 0 {
            names.clone().for_each(|name| *local.entry(name).or_default() += 1);
            if let Kind::Names(steps) = &node.kind {
                let steps = with_segment(steps);
                let is_local = |step: &Step| match step.segment {
                    Segment::Name(name) => local.get(word(name)).is_some_and(|count| *count > 0),
                    _ => false,
                };
                if !steps.iter().any(is_local) {
                    reference(out, text, steps);
                }
            }
        }
        let next = match &node.kind {
            Kind::For(part) => searched(nodes, text, node, part).into_iter().flatten().nth(*done),
            _ => node.children.get(*done).copied(),
        };
        if let Some(child) = next {
            *done += 1;
            open.push((child, 0));
        } else {
            names.for_each(|name| *local.entry(name).or_default() -= 1);
            open.pop();
        }
    }
    out.push(b']');
}

/// Of a `for` the original looks only at the collection and the condition. It finds them by their text among the
/// parts of the `for`, and parentheses have no text there. So one in parentheses is left out, and of two parts
/// with the same text the first one counts.
fn searched(nodes: &Nodes, text: &str, node: &Node, part: &For) -> [Option<Id>; 2] {
    let word = |id: Id| {
        let (from, to) = nodes.span(id);
        &text[from..to]
    };
    let has_text = |id: &Id| !matches!(nodes.0[*id].kind, Kind::Group);
    let find = |wanted: Id| {
        let mut children = node.children.iter().copied().filter(has_text);
        children.find(|child| word(*child) == word(wanted))
    };
    let collection = node.children.first().copied();
    let condition = node.children.last().copied().filter(|_| part.with_condition);
    [collection, condition].map(|wanted| wanted.and_then(find))
}

/// The steps before the first one that has no segment.
fn with_segment(steps: &[Step]) -> &[Step] {
    let end = steps.iter().position(|step| matches!(step.segment, Segment::Nothing));
    &steps[..end.unwrap_or(steps.len())]
}

fn reference(out: &mut Vec<u8>, text: &str, steps: &[Step]) {
    let separator = if out.last() == Some(&b'[') { "" } else { "," };
    out.extend_from_slice(format!("{separator}{{\"value\":\"").as_bytes());
    for (index, step) in steps.iter().enumerate() {
        if index > 0 {
            out.push(b'.');
        }
        out.extend(segment(text, step).unwrap_or_default());
    }
    let from = steps.first().map_or(0, |step| step.span.0);
    let to = steps.last().map_or(0, |step| step.span.1);
    let places = format!("\",\"startPosition\":{from},\"endPosition\":{to}}}");
    out.extend_from_slice(places.as_bytes());
}
