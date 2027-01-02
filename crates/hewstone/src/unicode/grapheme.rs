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

impl Class {
    fn may_join(self) -> bool {
        matches!(
            self,
            Self::Pictograph | Self::Regional | Self::L | Self::V | Self::T | Self::Lv | Self::Lvt
        )
    }
}

fn class(ranges: &Ranges, character: char) -> Class {
    match character {
        '\r' => return Class::Cr,
        '\n' => return Class::Lf,
        '\0'..='\x1f' | '\x7f' => return Class::Control,
        // The original takes this one for a sign of broken text.
        '\u{fffd}' => return Class::Control,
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
    /// A pictograph, then any Extend, then maybe a joiner. Here a flag and a Hangul syllable count as one too:
    /// UAX #29 begins a new cluster with a pictograph after them and a joiner, the original does not.
    pictograph: bool,
}

impl State {
    fn new(first: Class) -> Self {
        Self { last: first, odd_flag: first == Class::Regional, pictograph: first.may_join() }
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
        self.pictograph = next.may_join() || (self.pictograph && matches!(next, Extend | Zwj));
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

/// The length of the first `number` clusters of a text.
pub fn length(ranges: &Ranges, text: &str, number: usize) -> usize {
    let mut characters = text.char_indices().map(|(at, next)| (at, class(ranges, next)));
    let Some((_, first)) = characters.next().filter(|_| number > 0) else { return 0 };
    let mut state = State::new(first);
    let next = characters.filter(|(_, next)| state.breaks(*next)).nth(number - 1);
    next.map_or(text.len(), |(at, _)| at)
}
