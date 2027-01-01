//! Attributes and blocks.

use super::{
    assemble::{Item, Key},
    expression::Want,
    Converter, Step, Stop,
};
use crate::failure::{Failure, Kind};
use crate::json::push_string;
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec::Vec,
};

/// The first failures of a body. Its blocks are converted before its attributes.
#[derive(Default)]
struct Failures {
    /// With the number of the block.
    block: Option<(usize, Failure)>,
    attribute: Option<Failure>,
}

impl Converter<'_> {
    pub(super) fn file(&mut self) -> Step<()> {
        if self.text.starts_with('\u{feff}') {
            self.at = '\u{feff}'.len_utf8();
        }
        self.body()?;
        if self.at < self.source.len() {
            return Err(Stop::Invalid);
        }
        Ok(())
    }

    /// Reads items up to a closing brace or the end, and writes them as one object.
    fn body(&mut self) -> Step<()> {
        let (open, first, path, raw) =
            (self.out.len(), self.items.len(), self.path.len(), self.raw.len());
        let mut failures = Failures::default();
        self.out.push(b'{');
        loop {
            self.with_lines(true, Self::space)?;
            if self.at == self.source.len() || self.peek() == b'}' {
                break;
            }
            self.item(first, &mut failures)?;
            self.space()?;
            if !self.line_end()? && self.at < self.source.len() {
                return Err(Stop::Invalid);
            }
        }
        self.end_body(first, open, failures)?;
        self.path.truncate(path);
        self.raw.truncate(raw);
        Ok(())
    }

    fn item(&mut self, first: usize, failures: &mut Failures) -> Step<()> {
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        let path = self.path.len();
        self.path.push(Key { from, to, source: true });
        self.space()?;
        if self.peek() == b'=' {
            return self.attribute(first, path, failures);
        }
        while self.peek() != b'{' {
            let key = if self.peek() == b'"' {
                self.at += 1;
                let from = self.raw.len();
                self.literal_text()?;
                Key { from, to: self.raw.len(), source: false }
            } else {
                let (from, to) = self.name().ok_or(Stop::Invalid)?;
                Key { from, to, source: true }
            };
            self.path.push(key);
            self.space()?;
        }
        self.at += 1;
        let keys = (path, self.path.len());
        let from = self.out.len();
        self.deeper(Self::block_content)?;
        self.items.push(Item { path: keys, block: true, from, to: self.out.len() });
        if let Some(mut failure) = self.failure.take() {
            failure.blocks += 1;
            failures.block.get_or_insert((self.items.len() - 1, failure));
        }
        Ok(())
    }

    fn attribute(&mut self, first: usize, path: usize, failures: &mut Failures) -> Step<()> {
        self.at += 1;
        if self.items.len() > first {
            self.out.push(b',');
        }
        let from = self.out.len();
        let name = self.path[path];
        push_string(self.out, &self.source[name.from..name.to]);
        self.out.push(b':');
        self.expression(Want::Value)?;
        self.items.push(Item { path: (path, path + 1), block: false, from, to: self.out.len() });
        if let Some(failure) = self.failure.take() {
            failures.attribute.get_or_insert(failure);
        }
        Ok(())
    }

    /// What follows the opening brace of a block, with the closing one.
    fn block_content(&mut self) -> Step<()> {
        self.space()?;
        if self.peek() == b'}' {
            self.at += 1;
            self.out.extend_from_slice(b"{}");
            return Ok(());
        }
        if self.line_end()? {
            self.body()?;
            return self.expect(b'}');
        }
        // One attribute on the line of the block.
        let (path, first) = (self.path.len(), self.items.len());
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        self.path.push(Key { from, to, source: true });
        self.space()?;
        if self.peek() != b'=' {
            return Err(Stop::Invalid);
        }
        self.out.push(b'{');
        let mut failures = Failures::default();
        self.attribute(first, path, &mut failures)?;
        self.out.push(b'}');
        self.failure = failures.attribute;
        self.items.truncate(first);
        self.path.truncate(path);
        self.space()?;
        self.expect(b'}')
    }

    fn end_body(&mut self, first: usize, open: usize, failures: Failures) -> Step<()> {
        let mut items = self.items.split_off(first);
        let simple = items.iter().all(|item| !item.block)
            && items.windows(2).all(|pair| self.compare(&pair[0], &pair[1]).is_lt());
        let mut block_failure = failures.block;
        if simple {
            self.out.push(b'}');
        } else {
            let in_source_order = items.clone();
            items.sort_by(|a, b| self.compare(a, b).then(a.block.cmp(&b.block)));
            for pair in
                items.windows(2).filter(|pair| self.shared(&pair[0], &pair[1]) == keys(&pair[0]))
            {
                match (pair[0].block, pair[1].block) {
                    (false, false) => return Err(Stop::Invalid),
                    (true, true) if keys(&pair[0]) < keys(&pair[1]) => {
                        block_failure = self.first_conflict(&in_source_order, first, block_failure);
                        break;
                    }
                    _ => {}
                }
            }
            self.write_body(&items, open);
        }
        self.failure = block_failure.map(|(_, failure)| failure).or(failures.attribute);
        Ok(())
    }

    /// Finds the first block whose labels do not fit to those before it. The failure inside a block comes
    /// before its own.
    fn first_conflict(
        &self,
        items: &[Item],
        first: usize,
        inside: Option<(usize, Failure)>,
    ) -> Option<(usize, Failure)> {
        // Each place, by the number of the one above it and its key: its own number, and whether blocks end there.
        let mut places: BTreeMap<(usize, &[u8]), (usize, bool)> = BTreeMap::new();
        for (index, item) in items.iter().enumerate().filter(|(_, item)| item.block) {
            let number = first + index;
            let conflict = self.conflict(&mut places, *item);
            return match (&inside, conflict) {
                // Labels are looked at before the content of the block, and its end after that.
                (Some((at, _)), Some(Kind::AmongLabels(_)) | None) if *at == number => inside,
                (_, Some(kind)) => Some((number, Failure { blocks: 1, kind })),
                (_, None) => continue,
            };
        }
        inside
    }

    /// Adds a block to the places. What is wrong with it there.
    fn conflict<'s>(
        &'s self,
        places: &mut BTreeMap<(usize, &'s [u8]), (usize, bool)>,
        item: Item,
    ) -> Option<Kind> {
        let path = &self.path[item.path.0..item.path.1];
        let text = |key: &Key| String::from_utf8_lossy(self.key_text(*key)).to_string();
        let mut above = 0;
        for (index, key) in path.iter().enumerate() {
            let ends = index + 1 == path.len();
            let next = (places.len() + 1, ends);
            let known = *places.entry((above, self.key_text(*key))).or_insert(next);
            above = known.0;
            if known.1 && !ends {
                let names: Vec<String> = path.iter().map(text).collect();
                return Some(Kind::BelowBlocks(names.join(".")));
            }
            if ends && !known.1 {
                return Some(Kind::AmongLabels(text(key)));
            }
        }
        None
    }
}

fn keys(item: &Item) -> usize {
    item.path.1 - item.path.0
}
