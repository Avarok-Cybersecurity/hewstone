//! Templates: from the pieces in the order of the text to nodes inside each other.

use super::{For, Id, Kind, Nodes};
use crate::diagnose::Span;
use alloc::{boxed::Box, vec, vec::Vec};

type Name = Span;

/// A part of a template as it stands in the text. Each marker goes from its `%{` to its `}`.
pub enum Piece {
    Text(Span),
    Value(Id),
    If(Span, Id),
    For(Span, Option<Name>, Name, Id),
    Else(Span),
    /// `%{endif}` or `%{endfor}`.
    End(Span),
}

/// A directive that is open.
struct Open {
    kind: OpenKind,
    marker: Span,
    /// The parts of what it stands in.
    around: Vec<Id>,
}

enum OpenKind {
    /// With its condition, and once `%{else}` was there, what stands before that.
    If(Id, Option<Id>),
    For(Option<Name>, Name, Id),
}

/// The nodes of a template whose directives all have their ends. `span` is all of it; `whole` if it stands in
/// quotes, in which case a single interpolation is the value itself.
pub fn build(nodes: &mut Nodes, pieces: Vec<Piece>, span: Span, whole: bool) -> Id {
    if let ([Piece::Value(only)], true) = (pieces.as_slice(), whole) {
        return nodes.add(Kind::Wrap, span, span, vec![*only]);
    }
    let mut parts = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(span) => parts.push(nodes.literal("string", span)),
            Piece::Value(id) => parts.push(id),
            Piece::If(marker, condition) => {
                let around = core::mem::take(&mut parts);
                open.push(Open { kind: OpenKind::If(condition, None), marker, around });
            }
            Piece::For(marker, key, value, collection) => {
                let around = core::mem::take(&mut parts);
                open.push(Open { kind: OpenKind::For(key, value, collection), marker, around });
            }
            Piece::Else(marker) => {
                let branch = body(nodes, core::mem::take(&mut parts), marker.0);
                if let Some(Open { kind: OpenKind::If(_, yes), .. }) = open.last_mut() {
                    *yes = Some(branch);
                }
            }
            Piece::End(end) => {
                let inside = body(nodes, core::mem::take(&mut parts), end.0);
                let Some(Open { kind, marker, around }) = open.pop() else { continue };
                parts = around;
                parts.push(close(nodes, &kind, marker, end, inside));
            }
        }
    }
    let (_, end) = span;
    let first = if let Some(first) = parts.first() {
        *first
    } else {
        parts.push(nodes.literal("string", (end, end)));
        parts[0]
    };
    nodes.add(Kind::Template, span, nodes.range(first), parts)
}

/// What stands between two markers.
fn body(nodes: &mut Nodes, mut parts: Vec<Id>, end: usize) -> Id {
    if parts.is_empty() {
        parts.push(nodes.literal("string", (end, end)));
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    let span = (nodes.span(first).0, nodes.span(last).1);
    nodes.add(Kind::Template, span, nodes.range(first), parts)
}

fn close(nodes: &mut Nodes, kind: &OpenKind, marker: Span, end: Span, inside: Id) -> Id {
    let span = (marker.0, end.1);
    match *kind {
        OpenKind::If(condition, yes) => {
            let (yes, no) = match yes {
                Some(yes) => (yes, inside),
                None => (inside, body(nodes, Vec::new(), end.0)),
            };
            let range = nodes.range(condition);
            nodes.add(Kind::Conditional, span, range, vec![condition, yes, no])
        }
        OpenKind::For(key, value, collection) => {
            let parts = For {
                open: marker,
                close: end,
                key,
                value,
                grouped: false,
                with_key: false,
                with_condition: false,
            };
            let children = vec![collection, inside];
            let inner = nodes.add(Kind::For(Box::new(parts)), span, marker, children);
            nodes.add(Kind::Join, span, marker, vec![inner])
        }
    }
}
