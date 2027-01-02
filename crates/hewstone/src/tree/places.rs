//! Lines and columns of places, as the trees have them.

use super::{Kind, Node};
use crate::{diagnose::Positions, diagnose::Span};
use alloc::{format, vec::Vec};

/// Places with their lines and columns, sorted.
pub struct Places(Vec<(usize, (usize, usize))>);

/// The numbers of a position: the first line is 0 and so is its first column, but not those of later lines.
pub fn from_zero((line, column): (usize, usize)) -> (usize, usize) {
    (line - 1, if line == 1 { column - 1 } else { column })
}

impl Places {
    /// Everything that the nodes show, looked up in one pass through the text.
    pub fn of(nodes: &[Node], text: &str, positions: &Positions) -> Self {
        let mut places = Vec::new();
        let mut add = |(from, to): Span| places.extend([from, to]);
        for node in nodes {
            add(node.span);
            add(node.range);
            match &node.kind {
                Kind::Names(steps) | Kind::Steps(steps) => {
                    steps.iter().for_each(|step| add(step.span));
                }
                Kind::Call(call) => {
                    [call.name, call.open, call.close].into_iter().for_each(&mut add)
                }
                Kind::For(part) => [part.open, part.close].into_iter().for_each(&mut add),
                _ => {}
            }
        }
        places.sort_unstable();
        places.dedup();
        let mut reader = positions.reader(text);
        Self(places.into_iter().map(|place| (place, from_zero(reader.at(place)))).collect())
    }

    /// Writes a range as JSON.
    pub fn push(&self, out: &mut Vec<u8>, (from, to): Span) {
        for (name, place) in [("{\"start\":", from), (",\"end\":", to)] {
            let found = self.0.binary_search_by_key(&place, |(at, _)| *at);
            let (line, column) = found.map_or((0, 0), |index| self.0[index].1);
            let place = format!("{name}{{\"line\":{line},\"column\":{column},\"byte\":{place}}}");
            out.extend_from_slice(place.as_bytes());
        }
        out.push(b'}');
    }
}
