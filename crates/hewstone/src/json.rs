//! JSON text.

use crate::bytes;
use alloc::vec::Vec;

/// Appends text as the inside of a JSON string.
pub fn push_escaped(out: &mut Vec<u8>, text: &[u8]) {
    let mut from = 0;
    loop {
        let at = bytes::find_escaped(text, from);
        out.extend_from_slice(&text[from..at]);
        let Some(byte) = text.get(at) else { return };
        match *byte {
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            byte @ (b'"' | b'\\') => out.extend_from_slice(&[b'\\', byte]),
            byte => {
                let digit = |value: u8| b"0123456789abcdef"[usize::from(value)];
                out.extend_from_slice(&[
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    digit(byte >> 4),
                    digit(byte & 15),
                ]);
            }
        }
        from = at + 1;
    }
}

/// Appends text as a JSON string.
pub fn push_string(out: &mut Vec<u8>, text: &[u8]) {
    out.push(b'"');
    push_escaped(out, text);
    out.push(b'"');
}
