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
mod unicode;

pub use error::Error;

use alloc::vec::Vec;

/// How deep brackets, blocks and templates may be inside each other. JavaScript gives a call about one
/// megabyte of stack, and the most a level takes of it is near 1.3 KB.
pub const MAX_DEPTH: usize = 300;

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
