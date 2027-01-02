#![no_std]
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod bytes;
mod convert;
mod diagnose;
mod error;
mod failure;
mod json;
mod tree;
mod unicode;

pub use error::Error;

use alloc::vec::Vec;

/// How deep brackets, blocks and templates may be inside each other. What is open lies on a stack in the
/// memory of the library and not on the one of the thread, so this can be as large as is useful.
pub const MAX_DEPTH: usize = 5000;

/// Appends the JSON of an HCL text to `out`. The keys of every object are sorted by their bytes.
///
/// After an error there may be a part of the JSON in `out`.
pub fn write_json(text: &str, out: &mut Vec<u8>) -> Result<(), Error> {
    match convert::convert(text, out) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(failure)) => Err(Error::new(text, Ok(failure))),
        Err(stop) => Err(Error::new(text, Err(stop))),
    }
}

/// Appends the tree of a single expression as JSON to `out`: what it is made of and where that stands.
///
/// The text stands for itself, without the `${ }` around it. Nothing is evaluated.
pub fn write_expression_tree(text: &str, out: &mut Vec<u8>) -> Result<(), Error> {
    let (diagnosis, nodes, root) = diagnose::read_expression(text);
    if !diagnosis.is_fine() {
        return Err(Error::in_expression(text, &diagnosis));
    }
    if tree::write_tree(out, &nodes, root, text, &diagnosis.positions) {
        Ok(())
    } else {
        Err(Error::large_tree())
    }
}

/// Appends the references in a single expression as a JSON array to `out`, in the order of its tree. Each has
/// its steps with dots between them, and where it stands in bytes. Names that a `for` introduces are none, and
/// its key and its value are not looked at, as in `@cdktf/hcl2json`.
pub fn write_references(text: &str, out: &mut Vec<u8>) -> Result<(), Error> {
    let (diagnosis, nodes, root) = diagnose::read_expression(text);
    if !diagnosis.is_fine() {
        return Err(Error::in_expression(text, &diagnosis));
    }
    tree::write_references(out, &nodes, root, text);
    Ok(())
}
