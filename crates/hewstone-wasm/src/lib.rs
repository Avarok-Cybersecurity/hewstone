//! The module inside the npm package. The host writes the name of the file and its text into one
//! buffer, calls one of three functions, and reads JSON or the text of the error from another one.
//!
//! There is no `unsafe` block here. The attributes that name the exports count as unsafe code for the
//! compiler, because two functions of one name would clash when they are linked; each says so.
#![deny(unsafe_code)]

use std::{borrow::Cow, cell::RefCell};

#[derive(Default)]
struct Buffers {
    input: Vec<u8>,
    output: Vec<u8>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::default();
}

/// Makes the input `len` bytes long, keeps what is in it, and returns where it is.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn input(len: usize) -> *mut u8 {
    BUFFERS.with_borrow_mut(|buffers| {
        buffers.input.resize(len, 0);
        buffers.input.as_mut_ptr()
    })
}

/// Takes the input apart, `name` bytes of file name and then the text, and puts what `write` makes of the text
/// into the output. Returns 1 when that is JSON and 0 when it is the text of an error.
fn answer(
    (name, len): (usize, usize),
    write: fn(&str, &mut Vec<u8>) -> Result<(), hewstone::Error>,
) -> u32 {
    BUFFERS.with_borrow_mut(|buffers| {
        let (name, text) = buffers.input[..len].split_at(name);
        buffers.output.clear();
        // The host encodes the text; this only makes sure of it.
        let text =
            std::str::from_utf8(text).map_or_else(|_| String::from_utf8_lossy(text), Cow::Borrowed);
        match write(&text, &mut buffers.output) {
            Ok(()) => 1,
            Err(error) => {
                buffers.output.clear();
                let name = String::from_utf8_lossy(name);
                buffers.output.extend_from_slice(error.message(&name).as_bytes());
                0
            }
        }
    })
}

/// Converts a file.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn convert(name: usize, len: usize) -> u32 {
    answer((name, len), hewstone::write_json)
}

/// The tree of an expression.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn expression_tree(name: usize, len: usize) -> u32 {
    answer((name, len), hewstone::write_expression_tree)
}

/// The references in an expression.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn references(name: usize, len: usize) -> u32 {
    answer((name, len), hewstone::write_references)
}

/// Where the output is.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn output() -> *const u8 {
    BUFFERS.with_borrow(|buffers| buffers.output.as_ptr())
}

/// How many bytes the output has.
#[allow(unsafe_code)] // an export
#[no_mangle]
extern "C" fn output_len() -> usize {
    BUFFERS.with_borrow(|buffers| buffers.output.len())
}
