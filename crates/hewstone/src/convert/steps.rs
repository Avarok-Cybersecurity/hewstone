//! Expressions inside expressions, without calls inside calls: what is open lies on a stack of its own, so the
//! depth of a text does not use up the stack of the engine.

use super::{
    calls::{Call, For},
    collection::{Array, Object},
    expression::{Branch, Expression, Read, Want},
    quoted::Single,
    template::Waiting,
    Converter, Step, Stop,
};
use crate::MAX_DEPTH;

/// Something that is open and waits for the expression inside it.
pub enum Frame<'a> {
    /// A conditional that waits for one of its results.
    Branch(Branch),
    /// With the place of the opening sign.
    Parentheses(usize),
    /// `a[b]`, with what was read of `a`.
    Element(Read),
    Array(Array),
    Object(Object),
    For(For),
    Call(Call),
    Single(Single),
    Template(Waiting<'a>),
}

/// What follows from a step.
pub enum Turn<'a> {
    /// An expression is needed for this.
    Ask(Frame<'a>, Want),
    /// A term without what may follow it.
    Term(Read),
    /// The expression is complete.
    Whole(Read),
    /// An operator was taken, and another term has to follow.
    Operand,
}

impl<'a> Converter<'a> {
    /// Reads an expression and writes what is wanted of it. The space after it is taken too.
    pub(super) fn expression(&mut self, want: Want) -> Step<Read> {
        let mut now = self.begin(want)?;
        let mut turn = Turn::Operand;
        loop {
            turn = match turn {
                Turn::Operand => self.operand(&mut now)?,
                Turn::Term(read) => {
                    self.free = now.free;
                    self.after_term(&mut now, read)?
                }
                Turn::Ask(frame, want) => {
                    if !matches!(frame, Frame::Branch(_)) {
                        self.go_down()?;
                    }
                    self.frames.push(frame);
                    self.outer.push(now);
                    now = self.begin(want)?;
                    Turn::Operand
                }
                Turn::Whole(read) => match self.resume(read, &mut now)? {
                    Some(turn) => turn,
                    None => return Ok(read),
                },
            };
        }
    }

    /// Gives an expression to what waits for it, as often as that asks for another one.
    fn resume(&mut self, read: Read, now: &mut Expression) -> Step<Option<Turn<'a>>> {
        let Some(frame) = self.frames.pop() else { return Ok(None) };
        let counted = !matches!(frame, Frame::Branch(_));
        let turn = match frame {
            Frame::Branch(branch) => self.after_branch(branch, read)?,
            Frame::Parentheses(from) => {
                self.expect(b')')?;
                Turn::Term(Read::other(from, self.at))
            }
            Frame::Element(of) => {
                self.expect(b']')?;
                Turn::Term(of.with_step(read.is_literal(), self.at))
            }
            Frame::Array(array) => self.after_item(array)?,
            Frame::Object(object) => self.after_object_part(object, read)?,
            Frame::For(part) => self.after_for_part(part)?,
            Frame::Call(call) => self.after_argument(call)?,
            Frame::Single(single) => self.after_single(single, read)?,
            Frame::Template(waiting) => self.after_sequence(waiting, read)?,
        };
        if let Turn::Ask(frame, want) = turn {
            self.frames.push(frame);
            *now = self.begin(want)?;
            return Ok(Some(Turn::Operand));
        }
        // What was open is closed, and the expression around it goes on.
        *now = self.outer.pop().ok_or(Stop::Invalid)?;
        self.depth -= usize::from(counted);
        Ok(Some(match turn {
            Turn::Whole(read) => self.finish(now, read)?,
            turn => turn,
        }))
    }

    /// Goes one level down.
    pub(super) fn go_down(&mut self) -> Step<()> {
        if self.depth == MAX_DEPTH {
            return Err(Stop::Deep(self.at));
        }
        self.depth += 1;
        Ok(())
    }
}
