#![no_std]
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod convert;
mod failure;
mod json;
mod unicode;

/// How deep brackets, blocks and templates may be inside each other.
pub const MAX_DEPTH: usize = 1000;
/// tmp
pub struct Error(alloc::string::String);
impl Error {
    /// tmp
    pub fn write(&self, _name: &[u8], out: &mut alloc::vec::Vec<u8>) { out.extend_from_slice(self.0.as_bytes()); }
}
/// tmp
pub fn write_json(text: &str, out: &mut alloc::vec::Vec<u8>) -> Result<(), Error> {
    match convert::convert(text, out) { Ok(Ok(())) => Ok(()), Ok(Err(f)) => Err(Error(alloc::format!("{f:?}"))), Err(s) => Err(Error(alloc::format!("{s:?}"))) }
}
