//! What the language takes from Unicode: the characters of names, the normal form of text, and what
//! counts as one column. Version 15.0; the tables are written by `scripts/gen-unicode.mjs`.

mod grapheme;
mod normalize;
mod packed;

use core::cell::OnceCell;
use normalize::Normalizer;
use packed::Ranges;

/// The tables, each unpacked when it is first needed: most files are ASCII and need none.
#[derive(Default)]
pub struct Unicode {
    names: OnceCell<Ranges>,
    visible: OnceCell<Ranges>,
    normalizer: OnceCell<Normalizer>,
}

impl Unicode {
    /// Whether a character beyond ASCII may begin a name.
    pub fn starts_name(&self, character: char) -> bool {
        self.names().value(character) == 1
    }

    /// Whether a character beyond ASCII may stand inside a name.
    pub fn continues_name(&self, character: char) -> bool {
        self.names().value(character) != 0
    }

    /// How many visible characters (extended grapheme clusters) the text has.
    pub fn count_visible(&self, text: &str) -> usize {
        grapheme::count(self.visible(), text)
    }

    /// The length of the first visible characters of a text.
    pub fn visible_length(&self, text: &str, number: usize) -> usize {
        // The character after them belongs to the last one if it is a mark.
        if text.as_bytes().get(..=number).is_some_and(<[u8]>::is_ascii) {
            return number;
        }
        grapheme::length(self.visible(), text, number)
    }

    /// Appends the text in the normal form NFC.
    pub fn normalize(&self, text: &str, out: &mut alloc::string::String) {
        if text.chars().all(|character| character < normalize::FIRST_AFFECTED) {
            out.push_str(text);
        } else {
            self.normalizer.get_or_init(Normalizer::new).push(text, out);
        }
    }

    fn names(&self) -> &Ranges {
        self.names.get_or_init(|| Ranges::unpack(include_bytes!("names.bin")))
    }

    fn visible(&self) -> &Ranges {
        self.visible.get_or_init(|| Ranges::unpack(include_bytes!("visible.bin")))
    }
}

#[cfg(test)]
mod tests;
