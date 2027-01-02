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

/// A body that is being read: what was there before it in `out`, `items`, `path` and `raw`.
struct Body {
    open: usize,
    first: usize,
    path: usize,
    raw: usize,
    failures: Failures,
    /// Of the block inside it that is read now: its keys in `path`, and where it begins in `out`.
    block: ((usize, usize), usize),
}

impl Converter<'_> {
    pub(super) fn file(&mut self) -> Step<()> {
        if self.text.starts_with('\u{feff}') {
            self.at = '\u{feff}'.len_utf8();
        }
        let mut outer = Vec::new();
        let mut body = self.begin_body();
        loop {
            self.with_lines(true, Self::space)?;
            if self.at < self.source.len() && self.peek() != b'}' {
                if self.item(&mut body)? {
                    outer.push(core::mem::replace(&mut body, self.begin_body()));
                    continue;
                }
            } else {
                self.end_body(body.first, body.open, body.failures)?;
                self.path.truncate(body.path);
                self.raw.truncate(body.raw);
                let Some(next) = outer.pop() else { break };
                body = next;
                self.expect(b'}')?;
                self.end_block(&mut body);
            }
            self.space()?;
            if !self.line_end()? && self.at < self.source.len() {
                return Err(Stop::Invalid);
            }
        }
        if self.at < self.source.len() {
            return Err(Stop::Invalid);
        }
        Ok(())
    }

    fn begin_body(&mut self) -> Body {
        let (open, first) = (self.out.len(), self.items.len());
        self.out.push(b'{');
        let (path, raw) = (self.path.len(), self.raw.len());
        Body { open, first, path, raw, failures: Failures::default(), block: ((0, 0), 0) }
    }

    /// Reads an attribute or a block. Whether it is a block whose body still has to be read.
    fn item(&mut self, body: &mut Body) -> Step<bool> {
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        let path = self.path.len();
        self.path.push(Key { from, to, source: true });
        self.space()?;
        if self.peek() == b'=' {
            self.attribute(body.first, path)?;
            if let Some(failure) = self.failure.take() {
                body.failures.attribute.get_or_insert(failure);
            }
            return Ok(false);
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
        body.block = ((path, self.path.len()), self.out.len());
        self.go_down()?;
        self.space()?;
        if self.line_end()? {
            return Ok(true);
        }
        self.short_block()?;
        self.end_block(body);
        Ok(false)
    }

    /// Notes a block that has been written.
    fn end_block(&mut self, body: &mut Body) {
        self.depth -= 1;
        let (keys, from) = body.block;
        self.add_item(keys, true, from);
        if let Some(mut failure) = self.failure.take() {
            failure.blocks += 1;
            body.failures.block.get_or_insert((self.items.len() - 1, failure));
        }
    }

    fn attribute(&mut self, first: usize, path: usize) -> Step<()> {
        self.at += 1;
        if self.items.len() > first {
            self.out.push(b',');
        }
        let from = self.out.len();
        let name = self.path[path];
        push_string(self.out, &self.source[name.from..name.to]);
        self.out.push(b':');
        self.expression(Want::Value)?;
        self.add_item((path, path + 1), false, from);
        Ok(())
    }

    /// The content of a block on one line, which is one attribute or nothing, with the closing brace.
    fn short_block(&mut self) -> Step<()> {
        self.out.push(b'{');
        if self.peek() != b'}' {
            let (path, first) = (self.path.len(), self.items.len());
            let (from, to) = self.name().ok_or(Stop::Invalid)?;
            self.path.push(Key { from, to, source: true });
            self.space()?;
            if self.peek() != b'=' {
                return Err(Stop::Invalid);
            }
            self.attribute(first, path)?;
            self.items.truncate(first);
            self.path.truncate(path);
            self.space()?;
        }
        self.out.push(b'}');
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
            let (in_source_order, mut conflict) = (items.clone(), false);
            items.sort_by(|a, b| self.compare(a, b).then(a.block.cmp(&b.block)));
            for pair in
                items.windows(2).filter(|pair| self.shared(&pair[0], &pair[1]) == keys(&pair[0]))
            {
                match (pair[0].block, pair[1].block) {
                    (false, false) => return Err(Stop::Invalid),
                    (true, true) if keys(&pair[0]) < keys(&pair[1]) => {
                        conflict = true;
                    }
                    _ => {}
                }
            }
            if conflict {
                block_failure = self.first_conflict(&in_source_order, first, block_failure);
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
