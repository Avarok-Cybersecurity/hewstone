//! Puts the items of an object or a body into the order of the result: sorted by key.

use super::Converter;
use crate::json::push_string;
use core::cmp::Ordering;

/// Where the text of a key is.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub from: usize,
    pub to: usize,
    /// In the source, or else in `raw`.
    pub source: bool,
}

/// An item that has been written, in the order of the source.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    /// Its keys in `path`: one, or for a block its type and its labels.
    pub path: (usize, usize),
    pub block: bool,
    /// The first bytes of its first key, as a number that sorts like the key.
    pub start: u64,
    /// Where it stands in the output. That of a block is its value, that of others has the key in front.
    pub from: usize,
    pub to: usize,
}

/// The first eight bytes of a key as a number, with zeros after a short one.
fn start_of(key: &[u8]) -> u64 {
    match key.first_chunk() {
        Some(bytes) => u64::from_be_bytes(*bytes),
        None => {
            (0..8).fold(0, |number, at| number << 8 | u64::from(key.get(at).copied().unwrap_or(0)))
        }
    }
}

impl Converter<'_> {
    /// Notes an item that has been written from `from` to the end of the output.
    pub(super) fn add_item(&mut self, path: (usize, usize), block: bool, from: usize) {
        let start = start_of(self.key_text(self.path[path.0]));
        self.items.push(Item { path, block, start, from, to: self.out.len() });
    }

    pub(super) fn key_text(&self, key: Key) -> &[u8] {
        if key.source {
            &self.source[key.from..key.to]
        } else {
            &self.raw.as_bytes()[key.from..key.to]
        }
    }

    fn path_of(&self, item: &Item) -> &[Key] {
        &self.path[item.path.0..item.path.1]
    }

    pub(super) fn compare(&self, a: &Item, b: &Item) -> Ordering {
        let texts = |item| self.path_of(item).iter().map(|key| self.key_text(*key));
        a.start.cmp(&b.start).then_with(|| texts(a).cmp(texts(b)))
    }

    /// How many keys two items share from the first on.
    pub(super) fn shared(&self, a: &Item, b: &Item) -> usize {
        let pairs = self.path_of(a).iter().zip(self.path_of(b));
        pairs.take_while(|(a, b)| self.key_text(**a) == self.key_text(**b)).count()
    }

    /// Ends an object whose items begin at `first` in `items` and, with its brace, at `open` in the output.
    /// Of two items with one key the later one stays.
    pub(super) fn end_object(&mut self, first: usize, open: usize) {
        let mut items = self.items.split_off(first);
        if !items.windows(2).all(|pair| self.compare(&pair[0], &pair[1]) == Ordering::Less) {
            items.sort_by(|a, b| self.compare(a, b));
            self.spare.clear();
            self.spare.push(b'{');
            for (index, item) in items.iter().enumerate() {
                if items.get(index + 1).is_some_and(|next| self.compare(item, next).is_eq()) {
                    continue;
                }
                if self.spare.len() > 1 {
                    self.spare.push(b',');
                }
                self.spare.extend_from_slice(&self.out[item.from..item.to]);
            }
            self.out.truncate(open);
            self.out.extend_from_slice(&self.spare);
        }
        self.out.push(b'}');
        self.items.append(&mut items);
        self.items.truncate(first);
    }

    /// Writes the sorted items of a body, its blocks as objects of labels around arrays. Blocks whose type
    /// is also the name of an attribute are left out.
    pub(super) fn write_body(&mut self, items: &[Item], open: usize) {
        let mut spare = core::mem::take(&mut self.spare);
        spare.clear();
        spare.push(b'{');
        let mut before: Option<&Item> = None;
        let mut attribute: Option<Key> = None;
        for item in items {
            let path = self.path_of(item);
            if item.block
                && attribute.is_some_and(|name| self.key_text(name) == self.key_text(path[0]))
            {
                continue;
            }
            let shared = before.map_or(0, |before| self.shared(before, item));
            if let Some(before) = before {
                let open_keys = before.path.1 - before.path.0;
                if before.block && shared < open_keys {
                    spare.push(b']');
                    spare.resize(spare.len() + open_keys - 1 - shared, b'}');
                }
                spare.push(b',');
            }
            if item.block {
                for (index, key) in path.iter().enumerate().skip(shared) {
                    push_string(&mut spare, self.key_text(*key));
                    spare.extend_from_slice(if index + 1 == path.len() { b":[" } else { b":{" });
                }
            } else {
                attribute = Some(path[0]);
            }
            spare.extend_from_slice(&self.out[item.from..item.to]);
            before = Some(item);
        }
        if let Some(last) = before.filter(|item| item.block) {
            spare.push(b']');
            spare.resize(spare.len() + last.path.1 - last.path.0 - 1, b'}');
        }
        spare.push(b'}');
        if open == 0 {
            // The whole file: nothing stands before it.
            core::mem::swap(self.out, &mut spare);
        } else {
            self.out.truncate(open);
            self.out.extend_from_slice(&spare);
        }
        self.spare = spare;
    }
}
