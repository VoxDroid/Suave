//! One line of text that is being edited. Places are counted in characters, never in bytes, and never inside a character
//! made of several (combining accents, emoji with skin tones and joiners count as one step where that is cheap to know).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub text: String,
    /// Where the next letter goes, in characters from the start.
    pub caret: usize,
    /// The other end of the selection; the same as `caret` when nothing is selected.
    pub anchor: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}
/// One less than the length it stays below.
const MOST: usize = 999;

/// Marks, selectors and joiners that are drawn as part of what stands before them. Not every script there is: the ones
/// whose ranges are short to write down, and all that emoji are built from.
fn extends(c: char) -> bool {
    matches!(c as u32,
        0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x5BF | 0x5C1..=0x5C2 | 0x5C4..=0x5C5 | 0x5C7
        | 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7..=0x6E8 | 0x6EA..=0x6ED
        | 0x900..=0x903 | 0x93A..=0x93C | 0x93E..=0x94F | 0x951..=0x957 | 0x962..=0x963
        | 0x981..=0x983 | 0x9BC | 0x9BE..=0x9C4 | 0x9C7..=0x9C8 | 0x9CB..=0x9CD
        | 0xBBE..=0xBC2 | 0xBC6..=0xBC8 | 0xBCA..=0xBCD
        | 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0xEB1 | 0xEB4..=0xEBC | 0xEC8..=0xECD
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200C..=0x200D | 0x20D0..=0x20FF | 0x302A..=0x302F | 0x3099..=0x309A
        | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF)
}
/// Half of a flag.
fn regional(c: char) -> bool {
    matches!(c as u32, 0x1F1E6..=0x1F1FF)
}
/// Is `c[i]` part of the same character as the one before it? `i` is inside the text, not at its start.
fn joined(c: &[char], i: usize) -> bool {
    let (a, b) = (c[i - 1], c[i]);
    // A joiner glues pictures together: families, professions.
    let glued = a == '\u{200D}' && matches!(b as u32, 0x2300..=0x2BFF | 0x1F000..=0x1FAFF);
    // Flags pair up from the start of their run.
    let pair = regional(a) && regional(b) && c[..i].iter().rev().take_while(|c| regional(**c)).count() % 2 == 1;
    extends(b) || glued || pair
}
/// The first place from `i` on that is between two characters.
fn whole(c: &[char], i: usize) -> usize {
    let mut i = i.min(c.len());
    while i > 0 && i < c.len() && joined(c, i) {
        i += 1;
    }
    i
}
fn left(c: &[char], i: usize) -> usize {
    let mut i = i.saturating_sub(1);
    while i > 0 && joined(c, i) {
        i -= 1;
    }
    i
}
#[derive(PartialEq)]
enum Class {
    Space,
    Word,
    Other,
}
fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if c.is_alphanumeric() || c == '_' || extends(c) {
        Class::Word
    } else {
        Class::Other
    }
}
/// Where a step from `i` ends.
fn step(c: &[char], i: usize, to: To) -> usize {
    let n = c.len();
    match to {
        To::Start => 0,
        To::End => n,
        To::Left => left(c, i),
        To::Right => whole(c, i + 1),
        // To the start of this word or the one before, as text fields of Windows do.
        To::WordLeft => {
            let mut i = i;
            while i > 0 && class(c[left(c, i)]) == Class::Space {
                i = left(c, i);
            }
            if i > 0 {
                let of = class(c[left(c, i)]);
                while i > 0 && class(c[left(c, i)]) == of {
                    i = left(c, i);
                }
            }
            i
        }
        // To the start of the next one.
        To::WordRight => {
            let mut i = i;
            if i < n && class(c[i]) != Class::Space {
                let of = class(c[i]);
                while i < n && class(c[i]) == of {
                    i = whole(c, i + 1);
                }
            }
            while i < n && class(c[i]) == Class::Space {
                i = whole(c, i + 1);
            }
            i
        }
    }
}
impl Field {
    /// With the caret at the end.
    pub fn new(text: &str) -> Field {
        let mut f = Field::default();
        f.insert(text);
        f
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    /// The selection, smaller place first.
    pub fn range(&self) -> (usize, usize) {
        let n = self.text.chars().count();
        let (a, b) = (self.caret.min(n), self.anchor.min(n));
        (a.min(b), a.max(b))
    }
    pub fn selected(&self) -> &str {
        let (a, b) = self.range();
        &self.text[self.byte(a)..self.byte(b)]
    }
    /// The text before this place.
    pub fn before(&self, at: usize) -> &str {
        &self.text[..self.byte(at)]
    }
    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |(i, _)| i)
    }
    /// Type or paste: takes the place of the selection. Line breaks and tabs become spaces, other control characters vanish, and
    /// the whole stays below 1000 characters.
    pub fn insert(&mut self, s: &str) {
        let mut new = Vec::new();
        let mut cr = false;
        for ch in s.chars() {
            let after_cr = std::mem::replace(&mut cr, ch == '\r');
            match ch {
                // The second half of a Windows line break.
                '\n' if after_cr => {}
                '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => new.push(' '),
                c if c.is_control() => {}
                c => new.push(c),
            }
            // Somebody may paste a book.
            if new.len() > MOST {
                break;
            }
        }
        let (a, b) = self.range();
        let mut c: Vec<char> = self.text.chars().collect();
        let room = MOST.saturating_sub(c.len() - (b - a));
        if new.len() > room {
            let mut end = room;
            while end > 0 && joined(&new, end) {
                end -= 1;
            }
            new.truncate(end);
        }
        // Nothing that can be written must not wipe the selection either.
        if new.is_empty() {
            return;
        }
        let end = a + new.len();
        c.splice(a..b, new);
        // What was typed may join what follows, and the caret must not end up between them.
        self.caret = whole(&c, end);
        self.anchor = self.caret;
        self.text = c.into_iter().collect();
    }
    /// `keep`: the anchor stays, so that the selection grows or shrinks. Without it a selection collapses towards that side
    /// on Left and Right, as in every text field.
    pub fn go(&mut self, to: To, keep: bool) {
        let c: Vec<char> = self.text.chars().collect();
        let (a, b) = self.range();
        self.caret = match to {
            To::Left if !keep && a != b => a,
            To::Right if !keep && a != b => b,
            _ => step(&c, self.caret.min(c.len()), to),
        };
        self.anchor = if keep { self.anchor.min(c.len()) } else { self.caret };
    }
    pub fn all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.chars().count();
    }
    /// Delete the selection, or else everything up to there.
    pub fn delete(&mut self, to: To) {
        let mut c: Vec<char> = self.text.chars().collect();
        let (mut a, mut b) = self.range();
        if a == b {
            let end = step(&c, a, to);
            (a, b) = (a.min(end), b.max(end));
        }
        c.drain(a..b);
        self.caret = whole(&c, a);
        self.anchor = self.caret;
        self.text = c.into_iter().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [To; 6] = [To::Left, To::Right, To::WordLeft, To::WordRight, To::Start, To::End];
    /// An accented e made of two, a thumb with a skin tone, a family of three, two flags.
    const E: &str = "e\u{301}";
    const THUMB: &str = "\u{1F44D}\u{1F3FD}";
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    const FLAGS: &str = "\u{1F1EB}\u{1F1F7}\u{1F1EF}\u{1F1F5}";

    /// What has to hold after anything at all.
    fn sound(f: &Field) {
        let c: Vec<char> = f.text.chars().collect();
        assert!(c.len() <= MOST, "{}", c.len());
        assert!(f.caret <= c.len() && f.anchor <= c.len(), "{f:?}");
        assert!(!c.iter().any(|c| c.is_control()));
        assert_eq!(whole(&c, f.caret), f.caret, "{f:?}");
        let (a, b) = f.range();
        assert_eq!(f.selected().chars().count(), b - a);
        assert_eq!(f.before(a).chars().count(), a);
    }

    #[test]
    fn typing_and_moving() {
        let mut f = Field::new("hello");
        assert_eq!((f.caret, f.anchor), (5, 5));
        f.go(To::Left, false);
        f.go(To::Left, true);
        assert_eq!((f.range(), f.selected()), ((3, 4), "l"));
        f.insert("p");
        assert_eq!((f.text.as_str(), f.caret, f.anchor), ("helpo", 4, 4));
        f.all();
        assert_eq!(f.selected(), "helpo");
        f.insert("x");
        assert_eq!((f.text.as_str(), f.caret), ("x", 1));
        assert_eq!(f.before(99), "x");
    }
    #[test]
    fn a_selection_collapses_towards_the_side() {
        let mut f = Field::new("abcdef");
        f.go(To::Start, false);
        f.go(To::Right, false);
        f.go(To::Right, true);
        f.go(To::Right, true);
        assert_eq!(f.selected(), "bc");
        let mut g = f.clone();
        f.go(To::Left, false);
        assert_eq!((f.caret, f.anchor), (1, 1));
        g.go(To::Right, false);
        assert_eq!((g.caret, g.anchor), (3, 3));
        g.go(To::Start, true);
        assert_eq!((g.caret, g.anchor, g.selected()), (0, 3, "abc"));
    }
    #[test]
    fn words() {
        let mut f = Field::new("one two,  three");
        let mut at = vec![];
        while f.caret > 0 {
            f.go(To::WordLeft, false);
            at.push(f.caret);
        }
        assert_eq!(at, [10, 7, 4, 0]);
        at.clear();
        while f.caret < 15 {
            f.go(To::WordRight, false);
            at.push(f.caret);
        }
        assert_eq!(at, [4, 7, 10, 15]);
        f.delete(To::WordLeft);
        assert_eq!(f.text, "one two,  ");
        f.delete(To::WordLeft);
        assert_eq!(f.text, "one two");
        f.go(To::Start, false);
        f.delete(To::WordRight);
        assert_eq!(f.text, "two");
        f.delete(To::End);
        assert!(f.is_empty());
        for to in ALL {
            f.delete(to);
            f.go(to, true);
            sound(&f);
        }
    }
    #[test]
    fn a_character_of_several_is_one_step() {
        for one in [E, THUMB, FAMILY, "\u{1F1EB}\u{1F1F7}", "1\u{FE0F}\u{20E3}", "\u{E01}\u{E31}"] {
            let n = one.chars().count();
            let mut f = Field::new(&format!("a{one}b"));
            f.go(To::Left, false);
            f.go(To::Left, false);
            assert_eq!(f.caret, 1, "{one}");
            f.go(To::Right, false);
            assert_eq!(f.caret, 1 + n, "{one}");
            f.delete(To::Left);
            assert_eq!(f.text, "ab", "{one}");
            let mut f = Field::new(&format!("a{one}b"));
            f.go(To::Start, false);
            f.go(To::Right, false);
            f.delete(To::Right);
            assert_eq!(f.text, "ab", "{one}");
        }
        let mut f = Field::new(FLAGS);
        f.delete(To::Left);
        assert_eq!(f.text, "\u{1F1EB}\u{1F1F7}");
    }
    #[test]
    fn the_caret_never_lands_inside() {
        // An accent that follows: typing before it must end behind it.
        let mut f = Field::new("\u{301}x");
        f.go(To::Start, false);
        f.insert("e");
        assert_eq!(f.caret, 2);
        sound(&f);
    }
    #[test]
    fn what_cannot_be_written() {
        let mut f = Field::new("a\tb\r\nc\nd\re\u{2028}f\u{0}\u{7}\u{1b}\u{7f}g");
        assert_eq!(f.text, "a b c d e fg");
        f.all();
        for nothing in ["", "\u{8}", "\u{7f}\u{1}"] {
            f.insert(nothing);
            assert_eq!(f.text, "a b c d e fg");
        }
    }
    #[test]
    fn it_stays_below_a_thousand() {
        let mut f = Field::new(&"x".repeat(5000));
        assert_eq!((f.text.chars().count(), f.caret), (999, 999));
        f.insert("y");
        assert_eq!(f.text.chars().count(), 999);
        f.go(To::Left, true);
        f.insert("yz");
        assert!(f.text.ends_with("xy"));
        sound(&f);
        // A character of several goes in whole or not at all.
        let mut f = Field::new(&"x".repeat(997));
        f.insert(FAMILY);
        assert_eq!(f.text.chars().count(), 997);
        f.insert(&format!("{THUMB}{THUMB}"));
        assert_eq!(f.text.chars().count(), 999);
        let zalgo = format!("e{}", "\u{301}".repeat(100_000));
        let mut f = Field::new(&zalgo);
        assert!(f.is_empty());
        f.insert("ok");
        assert_eq!(f.text, "ok");
    }
    #[test]
    fn nonsense_places_do_no_harm() {
        let mut f = Field { text: "h\u{e9}llo".into(), caret: usize::MAX, anchor: 3 };
        assert_eq!((f.range(), f.selected()), ((3, 5), "lo"));
        f.go(To::Left, true);
        sound(&f);
        f = Field { text: "ab".into(), caret: 7, anchor: usize::MAX };
        f.delete(To::Left);
        assert_eq!(f.text, "a");
    }
    #[test]
    fn anything_in_any_order() {
        let bits =
            ["a", "B", "9", " ", "  ", ".", "_", E, THUMB, FAMILY, FLAGS, "\u{301}", "\u{200D}", "\u{1F1EB}", "\n", "\r", "\u{0}", "\u{5D0}", "\u{4E2D}", "\u{FEFF}", "\u{202E}"];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut roll = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        let mut f = Field::default();
        for _ in 0..20_000 {
            match roll(8) {
                0..=2 => f.insert(bits[roll(bits.len())]),
                3 => f.go(ALL[roll(6)], roll(2) == 0),
                4 => f.delete(ALL[roll(4)]),
                5 => f.insert(&bits[roll(bits.len())].repeat(roll(60))),
                6 if roll(10) == 0 => f.all(),
                _ => f.go(ALL[roll(4)], roll(2) == 0),
            }
            sound(&f);
        }
    }
}
