//! The sheet of shortcuts: how large it is, which half is up, what was typed and how far it is scrolled. What is on it is in
//! `base/shortcuts`, how it looks in `view/sheet`.
use crate::base::field::{Field, To};
use crate::base::shortcuts::{columns, found, without_taken, words, Found, TILING};
use crate::base::side::Side;
use crate::motion::Spring;
use crate::os::clip;
use crate::os::keys::Key;
use crate::shell::{Page, Panel, Shell};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// As wide as this where there is room for it, and never more than three columns.
const WIDE: f32 = 1280.0;
const NARROW: f32 = 340.0;
/// A longer half is scrolled. The lists are never less deep than it takes to say that nothing was found.
const TALLEST: f32 = 780.0;
const LEAST: f32 = 160.0;
/// Air at the sides, and between the columns.
pub const SIDE: f32 = 32.0;
pub const BETWEEN: f32 = 36.0;
/// From the top: air, the line with the two names and the field, and at the end air again.
pub const TOP: f32 = 8.0;
pub const HEAD: f32 = 58.0;
pub const END: f32 = 20.0;
/// What is said when Suave only runs beside the taskbar.
pub const NOTE: f32 = 30.0;
/// The name of a group, one line of it, and what follows before the next.
pub const NAME: f32 = 30.0;
pub const LINE: f32 = 28.0;
pub const AFTER: f32 = 16.0;

/// The lines that do what they say when they are clicked, like the help of a menu: the panels, all desktops and tiling. The keys are
/// those of the line.
const DEEDS: [(&str, Key); 9] = [
    ("Win | Alt Space", Key::Search),
    ("Win S | Win Q", Key::Search),
    ("Ctrl Alt Space", Key::Search),
    ("Win A", Key::Quick),
    ("Win N", Key::News),
    ("Win X", Key::Menu),
    ("Win Tab", Key::Overview),
    ("Win T", Key::Tiling),
    // The last, for it is the one that is here already.
    ("Win /", Key::Cancel),
];
pub fn deed(shortcut: &str) -> Option<Key> {
    DEEDS.iter().find(|d| d.0 == shortcut).map(|d| d.1)
}

pub struct Sheet {
    pub query: Field,
    /// Which half, and which it was.
    pub part: usize,
    pub was: usize,
    /// How far the sheet has come in, for what is on it.
    pub coming: Spring,
    pub turn: Spring,
    pub scroll: Spring,
    /// How far the half that is leaving was scrolled: it goes as it was.
    pub was_up: f32,
    /// The keys are Windows' own just now.
    pub beside: bool,
}
impl Default for Sheet {
    fn default() -> Self {
        // It keeps step with the shape, as what is in the other panels does.
        Self { query: Field::default(), part: 0, was: 0, coming: Spring::unit(0.0, 23.0), turn: Spring::unit(1.0, 20.0), scroll: Spring::px(0.0, 24.0), was_up: 0.0, beside: false }
    }
}

impl Shell {
    /// What a click on this line would do here and now.
    pub fn sheet_deed(&self, shortcut: &str) -> Option<Key> {
        deed(shortcut).filter(|k| match k {
            Key::Overview => self.has_desks(),
            // Only where the windows are ours to tile.
            Key::Tiling => self.whole.on,
            _ => true,
        })
    }
    /// The sheet makes way, and the line is done.
    pub fn sheet_do(&mut self, shortcut: &str) {
        let Some(key) = self.sheet_deed(shortcut) else { return };
        match key {
            // Quick settings and the menu of the bar come in its place by themselves.
            Key::Quick => return self.quick(Page::Main),
            Key::News => return self.quick(Page::News),
            Key::Menu => {}
            _ => self.show(None),
        }
        if key != Key::Cancel {
            self.on_key(key);
        }
    }
    pub fn sheet_w(&self) -> f32 {
        (self.g.w - self.thick(Side::Left) - self.thick(Side::Right) - 80.0).clamp(NARROW, WIDE)
    }
    pub fn sheet_columns(&self) -> usize {
        (((self.sheet_w() - 2.0 * SIDE + BETWEEN) / (NARROW + BETWEEN)) as usize).clamp(1, 3)
    }
    /// What is shown, each group with its column, and how tall the whole of it is.
    pub fn sheet_lists(&self, words: &[String], part: usize) -> (Vec<(Found, usize)>, f32) {
        let mut found = found(words, part);
        // Of these keys nothing is taken while no window tiles.
        found.retain(|f| f.name != TILING || self.prefs.tile);
        // And while they do, some of Windows' own are not Windows' any more.
        if self.whole.on && self.prefs.tile {
            without_taken(&mut found);
        }
        let tall: Vec<f32> = found.iter().map(|f| NAME + LINE * f.lines.len() as f32).collect();
        let (at, deep) = columns(&tall, self.sheet_columns(), AFTER);
        (found.into_iter().zip(at).collect(), deep)
    }
    /// Above the lists.
    fn sheet_above(&self) -> f32 {
        TOP + HEAD + if self.sheet.beside { NOTE } else { 0.0 }
    }
    /// As deep as what is shown needs, or as there is room for. Like the search, it follows what is typed.
    pub fn sheet_h(&self) -> f32 {
        let tall = self.sheet_lists(&words(&self.sheet.query.text), self.sheet.part).1;
        (self.sheet_above() + tall.max(LEAST) + END).min(TALLEST).min(self.g.h - self.thick(Side::Top) - self.thick(Side::Bottom) - 30.0)
    }
    /// How far what is shown can be scrolled.
    pub fn sheet_most(&self) -> f32 {
        let tall = self.sheet_lists(&words(&self.sheet.query.text), self.sheet.part).1;
        (tall - (self.sheet_h() - self.sheet_above() - END)).max(0.0)
    }
    /// The panel makes way for the one at the right: how wide the middle one is right now.
    pub fn pill_wide(&self) -> f32 {
        let pill = self.pill_w.x;
        // Beside an upright bar the two are too long to make way for each other; they become one on their way.
        if self.sheet.coming.x <= 0.0 || self.bar_at.upright() {
            return pill;
        }
        // On a small screen the sheet and the panel at the right would run into each other while one gives way to the other.
        let room = self.bar_at.length(self.screen()) - 2.0 * (self.side.x + self.quick_w.x.max(self.last_now()) + 70.0);
        pill - (pill - room).max(0.0) * (self.quick_d.x / 40.0).min(1.0)
    }
    pub fn sheet_scroll(&mut self, by: f32) {
        let to = self.pushed(self.sheet.scroll.goal + by, self.sheet_most());
        self.sheet.scroll.go(to);
        self.touch();
    }
    /// It opens at the start of the half that was looked at last.
    pub fn sheet_open(&mut self) {
        self.sheet.query = Field::default();
        self.sheet.scroll.set(0.0);
        self.sheet.turn.set(1.0);
        self.sheet.beside = !self.whole.on && !self.discreet;
    }
    /// One of the two names was chosen: that half, all of it.
    pub fn sheet_half(&mut self, part: usize) {
        if part == self.sheet.part && self.sheet.query.is_empty() {
            // It is up already: back to its start, gently.
            self.sheet.scroll.go(0.0);
            return self.touch();
        }
        self.sheet.query = Field::default();
        self.sheet.was_up = self.sheet.scroll.x;
        self.sheet.scroll.set(0.0);
        if part != self.sheet.part {
            (self.sheet.was, self.sheet.part) = (self.sheet.part, part);
            self.sheet.turn.set(0.0);
            self.sheet.turn.go(1.0);
        }
        self.touch();
        self.settle();
    }
    fn sheet_typed(&mut self) {
        self.sheet.scroll.set(0.0);
        self.sheet.turn.set(1.0);
        self.touch();
        self.settle();
    }
    pub fn sheet_type(&mut self, c: char) {
        if self.open == Some(Panel::Sheet) && !c.is_control() {
            self.sheet.query.insert(&c.to_string());
            self.sheet_typed();
        }
    }
    /// Escape is seen to before. Enter does nothing: there is nothing to start here.
    pub fn sheet_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        let page = self.sheet_h() - self.sheet_above() - END - LINE;
        let q = &mut self.sheet.query;
        match k {
            VK_TAB => return self.sheet_half(1 - self.sheet.part),
            VK_UP => return self.sheet_scroll(-LINE * 3.0),
            VK_DOWN => return self.sheet_scroll(LINE * 3.0),
            VK_PRIOR => return self.sheet_scroll(-page),
            VK_NEXT => return self.sheet_scroll(page),
            VK_LEFT => q.go(if ctrl { To::WordLeft } else { To::Left }, shift),
            VK_RIGHT => q.go(if ctrl { To::WordRight } else { To::Right }, shift),
            VK_HOME => q.go(To::Start, shift),
            VK_END => q.go(To::End, shift),
            VK_BACK | VK_DELETE => {
                q.delete(match (k, ctrl) {
                    (VK_BACK, false) => To::Left,
                    (VK_BACK, true) => To::WordLeft,
                    (_, false) => To::Right,
                    (_, true) => To::WordRight,
                });
                return self.sheet_typed();
            }
            VK_A if ctrl => q.all(),
            VK_V if ctrl => {
                if let Some(t) = clip::read() {
                    q.insert(&t);
                    return self.sheet_typed();
                }
            }
            VK_C if ctrl && !q.selected().is_empty() => {
                clip::write(q.selected());
            }
            _ => {}
        }
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::shortcuts::SUAVE;
    #[test]
    fn every_line_that_does_something_is_on_the_sheet() {
        let lines = || SUAVE.iter().filter(|g| g.name == "Panels" || g.name == "Dock and desktops").flat_map(|g| g.lines);
        for (keys, _) in DEEDS {
            assert_eq!(lines().filter(|l| l.0 == keys).count(), 1, "{keys}");
        }
        assert!(matches!(deed("Win A"), Some(Key::Quick)) && deed("Esc").is_none() && deed("Win 1-9").is_none());
    }
}
