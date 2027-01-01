//! Extended grapheme clusters (UAX #29): what a reader sees as one character. Columns count them.

use super::packed::Ranges;

/// Grapheme_Cluster_Break, with the numbers of `visible.bin`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Other,
    Cr,
    Lf,
    Control,
    Extend,
    Zwj,
    Regional,
    Prepend,
    SpacingMark,
    L,
    V,
    T,
    Lv,
    Lvt,
    Pictograph,
}

fn class(ranges: &Ranges, character: char) -> Class {
    match character {
        '\r' => return Class::Cr,
        '\n' => return Class::Lf,
        '\0'..='\x1f' | '\x7f' => return Class::Control,
        ' '..='~' => return Class::Other,
        '\u{ac00}'..='\u{d7a3}' => {
            let first = (u32::from(character) - 0xac00) % 28 == 0;
            return if first { Class::Lv } else { Class::Lvt };
        }
        _ => {}
    }
    match ranges.value(character) {
        1 => Class::Control,
        2 => Class::Extend,
        3 => Class::Zwj,
        4 => Class::Regional,
        5 => Class::Prepend,
        6 => Class::SpacingMark,
        7 => Class::L,
        8 => Class::V,
        9 => Class::T,
        10 => Class::Pictograph,
        _ => Class::Other,
    }
}

/// What came before, as far as the rules ask for it.
struct State {
    last: Class,
    /// An unpaired regional indicator is the last character.
    odd_flag: bool,
    /// A pictograph, then any Extend, then maybe a joiner.
    pictograph: bool,
}

impl State {
    fn new(first: Class) -> Self {
        Self {
            last: first,
            odd_flag: first == Class::Regional,
            pictograph: first == Class::Pictograph,
        }
    }

    /// Takes the next character, and says whether a new cluster begins with it.
    fn breaks(&mut self, next: Class) -> bool {
        use Class::*;
        let joined = match (self.last, next) {
            (Cr, Lf) => true,
            (Cr | Lf | Control, _) | (_, Cr | Lf | Control) => false,
            (L, L | V | Lv | Lvt) | (Lv | V, V | T) | (Lvt | T, T) => true,
            (_, Extend | Zwj | SpacingMark) | (Prepend, _) => true,
            (Zwj, Pictograph) => self.pictograph,
            (Regional, Regional) => self.odd_flag,
            _ => false,
        };
        self.pictograph = next == Pictograph || (self.pictograph && matches!(next, Extend | Zwj));
        self.odd_flag = next == Regional && !(joined && self.last == Regional);
        self.last = next;
        !joined
    }
}

pub fn count(ranges: &Ranges, text: &str) -> usize {
    let mut characters = text.chars().map(|character| class(ranges, character));
    let Some(first) = characters.next() else { return 0 };
    let mut state = State::new(first);
    1 + characters.filter(|next| state.breaks(*next)).count()
}

pub fn first(ranges: &Ranges, text: &str) -> usize {
    let mut characters = text.char_indices();
    let Some((_, first)) = characters.next() else { return 0 };
    let mut state = State::new(class(ranges, first));
    characters
        .find(|(_, next)| state.breaks(class(ranges, *next)))
        .map_or(text.len(), |(at, _)| at)
}
