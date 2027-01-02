//! Arrays and objects.

use super::{
    assemble::Key,
    expression::{Form, Read, Want},
    steps::{Frame, Turn},
    Converter, Step, Stop,
};
use crate::json::push_string;

pub struct Array {
    from: usize,
    want: Want,
}

/// Where the parts of an object begin: what was there before in `out`, `items`, `path` and `raw`.
pub struct Object {
    from: usize,
    want: Want,
    open: usize,
    first: usize,
    path: usize,
    raw: usize,
    /// Of the item that is read now: where its key begins in `raw`, or its text in `out` once the key was read.
    item: usize,
    value: bool,
}

/// What is wanted of the parts, when something as a whole is wanted: only a value is made of values.
fn inner(want: Want) -> bool {
    matches!(want, Want::Value | Want::Unwritten)
}

/// What was read. As part of a text an array or an object is copied.
fn written(want: Want, from: usize, to: usize) -> Turn<'static> {
    let form = if want == Want::Text { Form::Other } else { Form::Written };
    Turn::Term(Read::new(form, from, to))
}

impl<'a> Converter<'a> {
    pub(super) fn array(&mut self, want: Want) -> Step<Turn<'a>> {
        let from = self.at;
        self.at += 1;
        self.free = true;
        self.space()?;
        if self.word(b"for") {
            return self.for_expression(from, b']');
        }
        if inner(want) {
            self.out.push(b'[');
        }
        self.next_item(Array { from, want })
    }

    fn next_item(&mut self, array: Array) -> Step<Turn<'a>> {
        let value = inner(array.want);
        if self.peek() != b']' {
            let want = if value { Want::Value } else { Want::Nothing };
            return Ok(Turn::Ask(Frame::Array(array), want));
        }
        self.at += 1;
        if value {
            self.out.push(b']');
        }
        Ok(written(array.want, array.from, self.at))
    }

    pub(super) fn after_item(&mut self, array: Array) -> Step<Turn<'a>> {
        self.comma_before(b']')?;
        if inner(array.want) && self.peek() != b']' {
            self.out.push(b',');
        }
        self.next_item(array)
    }

    /// Takes a comma with the space around it, unless the closing bracket is next.
    pub(super) fn comma_before(&mut self, close: u8) -> Step<()> {
        self.space()?;
        if self.peek() != close {
            self.expect(b',')?;
            self.space()?;
        }
        Ok(())
    }

    pub(super) fn object(&mut self, want: Want) -> Step<Turn<'a>> {
        let from = self.at;
        self.at += 1;
        self.free = true;
        self.space()?;
        if self.word(b"for") {
            return self.for_expression(from, b'}');
        }
        self.free = false;
        let (open, first) = (self.out.len(), self.items.len());
        let (path, raw) = (self.path.len(), self.raw.len());
        if inner(want) {
            self.out.push(b'{');
        }
        self.next_key(Object { from, want, open, first, path, raw, item: raw, value: false })
    }

    fn next_key(&mut self, object: Object) -> Step<Turn<'a>> {
        let value = inner(object.want);
        if self.peek() != b'}' {
            let want = if value { Want::Text } else { Want::Nothing };
            let item = self.raw.len();
            return Ok(Turn::Ask(Frame::Object(Object { item, value: false, ..object }), want));
        }
        self.at += 1;
        if value {
            self.end_object(object.first, object.open);
        }
        self.path.truncate(object.path);
        self.raw.truncate(object.raw);
        Ok(written(object.want, object.from, self.at))
    }

    pub(super) fn after_object_part(&mut self, object: Object, read: Read) -> Step<Turn<'a>> {
        if !object.value {
            return self.after_key(object, read);
        }
        if inner(object.want) {
            let path = self.path.len();
            self.add_item((path - 1, path), false, object.item);
        }
        self.space()?;
        let separated = if self.peek() == b',' {
            self.at += 1;
            true
        } else {
            self.line_end()?
        };
        self.with_lines(true, Self::space)?;
        if !separated && self.peek() != b'}' {
            return Err(Stop::Invalid);
        }
        self.next_key(object)
    }

    fn after_key(&mut self, object: Object, read: Read) -> Step<Turn<'a>> {
        match (self.peek(), self.byte(self.at + 1)) {
            (b'=', b'=' | b'>') | (b':', b':') => return Err(Stop::Invalid),
            (b'=' | b':', _) => self.at += 1,
            _ => return Err(Stop::Invalid),
        }
        if !inner(object.want) {
            return Ok(Turn::Ask(Frame::Object(Object { value: true, ..object }), Want::Nothing));
        }
        let start = object.item;
        let key = if matches!(read.form, Form::Name | Form::Path | Form::Word) {
            self.raw.truncate(start);
            Key { from: read.from, to: read.to, source: true }
        } else {
            Key { from: start, to: self.raw.len(), source: false }
        };
        self.path.push(key);
        if self.items.len() > object.first {
            self.out.push(b',');
        }
        let item = self.out.len();
        let text = if key.source { self.source } else { self.raw.as_bytes() };
        push_string(self.out, &text[key.from..key.to]);
        self.out.push(b':');
        Ok(Turn::Ask(Frame::Object(Object { item, value: true, ..object }), Want::Value))
    }
}
