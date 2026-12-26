//! What swells out of the dock: the pictures of an app's windows, or its menu. And the deeds that take the place of the search field.
use super::*;
use crate::desk::peek::fit;
use crate::shell::dock::layout::{self, Act, Hover, Previews, Row};
use crate::shell::dock::Shown;

/// From where the contents come.
const FROM: (f32, f32) = (0.0, 8.0);
/// The round cross that closes a window.
const CROSS: f32 = 22.0;

/// What a picture of a window would take up, for where there is none to be had.
const MADE_UP: (f32, f32) = (16.0, 9.0);

impl Shell {
    pub(super) fn draw_bud(&mut self) {
        let b = self.bud_box();
        let Some(shown) = self.dock.shown.clone().filter(|_| b.h >= 1.0 && self.dock_d.x >= 1.0 && self.start_in.x < 0.4) else {
            // While somebody rests on an icon, the stage that is being made ready stays.
            if !matches!(self.dock.hover, Hover::Waiting(..)) && !self.dock.up {
                self.bud_dark();
            }
            return;
        };
        // The contents come up out of the dock, and go down into it.
        self.g.clip(rect(b.x, b.y, b.w, b.h + 12.0), 30.0);
        let spots = self.spots.len();
        let mut shots = vec![];
        let turn = self.dock.turn.x;
        if turn < 1.0 {
            if let Some(was) = self.dock.was.clone() {
                self.veil.0 = smooth(1.0 - turn * 2.2);
                if self.veil.0 > 0.01 {
                    self.bud_leaf(&was, &mut shots);
                }
                self.spots.truncate(spots);
            }
        }
        self.veil.0 = smooth(turn * 1.5 - 0.5);
        self.bud_leaf(&shown, &mut shots);
        self.veil = (1.0, 0.0);
        self.whole();
        self.g.unclip();
        if !self.dock.up {
            self.spots.truncate(spots);
        }
        self.bud_pictures(&shots);
    }
    fn bud_leaf(&mut self, shown: &Shown, shots: &mut Vec<(isize, Rect, f32)>) {
        let (w, h) = self.bud_size(shown);
        let (x, top) = (self.dock.x.x, self.dock_top());
        self.grown((x, top), self.dock.w.x, w, self.dock.come.x);
        let (left, up) = ((x - w / 2.0).round(), (top - h).round());
        if shown.menu {
            self.bud_menu(&shown.app, (left, up));
        } else {
            self.bud_cards(&shown.app, (left, up), shots);
        }
    }

    fn window_title(&self, h: isize, app: &str) -> String {
        let title = self.wins.iter().find(|w| w.id == h).map(|w| crate::row::steady(&w.title).to_owned()).unwrap_or_default();
        if title.is_empty() {
            self.name(app)
        } else {
            title
        }
    }
    /// The cross on a card or line, which comes out while the pointer is there.
    fn closer(&mut self, h: isize, c: (f32, f32), near: f32) {
        let t = self.theme;
        let id = Id::CardClose(h);
        let (hot, down) = self.feel(&id);
        let a = self.g.alpha;
        self.g.alpha = a * near.max(hot);
        let r = CROSS - down * 3.0;
        self.g.fill(rect(c.0 - r / 2.0, c.1 - r / 2.0, r, r), r / 2.0, t.body.mix(t.accent, hot));
        self.g.icon(i::CROSS, c, 9.0, t.text.mix(t.on_accent, hot));
        self.g.alpha = a;
        self.spot(&id, rect(c.0 - CROSS / 2.0 - 2.0, c.1 - CROSS / 2.0 - 2.0, CROSS + 4.0, CROSS + 4.0));
    }
    fn bud_cards(&mut self, app: &str, at: (f32, f32), shots: &mut Vec<(isize, Rect, f32)>) {
        let t = self.theme;
        let p = self.bud_previews(app);
        let windows = self.bud_windows(app);
        let come = self.dock.come.x;
        for (k, card) in p.cards.iter().enumerate() {
            let Some(h) = windows.get(k).copied() else { break };
            let r = card.moved(at.0, at.1);
            self.part(come, k, FROM);
            let id = Id::Card(h);
            let (hot, down) = self.feel(&id);
            let near = hot.max(if self.hot == Some(Id::CardClose(h)) && self.mouse.is_some() { 1.0 } else { 0.0 });
            let near = self.anim(&id, 3, near, true);
            let front = self.anim(&id, 2, (h == self.before) as u8 as f32, false);
            let ink = t.text.mix(t.on_held, front);
            self.g.fill(r.inset(down * 2.0, down * 2.0), if p.list { r.h / 2.0 } else { 20.0 }, t.raised.mix(t.higher, near).mix(t.held, front));
            self.spot(&id, r);
            let title = self.window_title(h, app);
            if p.list {
                self.picture(app, rect(r.x + 12.0, r.cy() - 10.0, 20.0, 20.0));
                self.g.text(&title, rect(r.x + 42.0, r.y, r.w - 80.0, r.h), 13.5, 500, ink, Left);
                self.closer(h, (r.right() - 18.0, r.cy()), near);
                continue;
            }
            let (head, picture) = Previews::parts(r);
            self.picture(app, rect(head.x + 2.0, head.cy() - 9.0, 18.0, 18.0));
            self.g.text(&title, rect(head.x + 28.0, head.y, head.w - 28.0 - CROSS - 8.0, head.h), 13.0, 600, ink, Left);
            self.closer(h, (head.right() - CROSS / 2.0, head.cy()), near);
            // The live picture lies over this. Where there is none, or not yet, it says whose window it is.
            self.g.fill(picture, 10.0, t.body);
            if self.discreet {
                let plate = fit(picture, MADE_UP);
                self.g.fill(plate, 8.0, t.higher);
                self.picture(app, plate.centred(36.0, 36.0));
            } else {
                self.picture(app, picture.centred(32.0, 32.0));
                shots.push((h, self.g.screen(picture), self.g.alpha));
            }
        }
        if p.more > 0 {
            let y = p.cards.last().map_or(layout::EDGE, |c| c.bottom() + 4.0);
            self.part(come, p.cards.len(), FROM);
            self.g.text(&format!("and {} more", p.more), rect(at.0, at.1 + y, p.wide, 36.0), 13.0, 500, t.dim, Centre);
        }
    }

    fn bud_menu(&mut self, app: &str, at: (f32, f32)) {
        let t = self.theme;
        let rows = self.bud_rows(app);
        let places: Vec<Rect> = layout::places(&rows).into_iter().map(|r| r.moved(at.0, at.1)).collect();
        let windows = self.bud_windows(app);
        let come = self.dock.come.x;
        let sel = self.dock.sel.filter(|i| rows.get(*i).is_some_and(|r| r.chooses()));
        self.part(come, 0, FROM);
        self.glide(sel.map(|i| places[i]), 13.0, t.raised);
        for (k, (row, r)) in rows.iter().copied().zip(places).enumerate() {
            self.part(come, k / 2, FROM);
            let glyph_at = (r.x + 20.0, r.cy());
            let words = rect(r.x + 42.0, r.y, r.w - 52.0, r.h);
            let down = if row.chooses() { self.feel(&Id::Row(k)).1 } else { 0.0 };
            match row {
                Row::Head => {
                    self.picture(app, rect(r.x + 7.0, r.y + 3.0, 28.0, 28.0));
                    let name = self.name(app);
                    self.g.text(&name, rect(words.x + 3.0, r.y + 1.0, words.w, 32.0), 15.0, 700, t.text, Left);
                }
                Row::Name(name) => self.g.text(name, rect(r.x + 10.0, r.y + 6.0, r.w - 20.0, r.h - 6.0), 12.5, 600, t.accent, Left),
                Row::Gap => {}
                Row::Recent(n) => {
                    let Some(j) = self.dock.jumps.as_ref().filter(|j| j.0 == app).and_then(|j| j.1.get(n)).cloned() else { continue };
                    match self.icons.get(&j.target) {
                        Some(Some(b)) => self.g.image(b, rect(glyph_at.0 - 9.0, glyph_at.1 - 9.0, 18.0, 18.0)),
                        _ => self.g.icon(i::FILE, glyph_at, 15.0, t.dim),
                    }
                    self.g.text(&j.name, words, 13.5, 500, t.text, Left);
                }
                Row::Window(n) => {
                    let Some(h) = windows.get(n).copied() else { continue };
                    let title = self.window_title(h, app);
                    let ink = if h == self.before { t.accent } else { t.text };
                    self.g.fill(rect(glyph_at.0 - 3.0, glyph_at.1 - 3.0, 6.0, 6.0), 3.0, if h == self.before { t.accent } else { t.dim });
                    self.g.text(&title, Rect { w: words.w - CROSS - 4.0, ..words }, 13.5, 500, ink, Left);
                    let near = self.anim(&Id::CardClose(h), 2, (sel == Some(k)) as u8 as f32, true);
                    self.closer(h, (r.right() - 18.0, r.cy()), near);
                }
                Row::Act(act) => {
                    let (glyph, word) = self.deed_words(app, act, windows.len());
                    self.g.icon(glyph, (glyph_at.0, glyph_at.1 + down), 15.0, t.text);
                    self.g.text(word, words.moved(0.0, down), 13.5, 500, t.text, Left);
                }
            }
            if row.chooses() {
                // Below the cross, which was written down first: the line is put in front of it in the list.
                let before = self.spots.iter().rposition(|s| matches!(s.0, Id::CardClose(h) if s.1.cy() == r.cy() && windows.contains(&h)));
                match before {
                    Some(i) => self.spots.insert(i, (Id::Row(k), r)),
                    None => self.spot(&Id::Row(k), r),
                }
            }
        }
    }
    fn deed_words(&self, app: &str, act: Act, windows: usize) -> (char, &'static str) {
        match act {
            Act::New => (i::PLUS, if windows > 0 { "New window" } else { "Open" }),
            Act::Admin => (i::SHIELD, "Run as administrator"),
            Act::Folder => (i::FOLDER, "Open file location"),
            Act::Pin if self.pinned(app) => (i::UNPIN, "Unpin from dock"),
            Act::Pin => (i::PIN, "Pin to dock"),
            Act::Close => (i::CROSS, if windows > 1 { "Close all windows" } else { "Close window" }),
        }
    }

    /// What can be done with an app that was right clicked in the search, where the field is. `seen`: how far it has come.
    pub(super) fn draw_deeds(&mut self, field: Rect, seen: f32) {
        let app = self.dock.deeds_of.clone();
        if app.is_empty() || seen < 0.01 {
            return;
        }
        let t = self.theme;
        let was = self.g.alpha;
        self.g.alpha = was * seen;
        self.picture(&app, rect(field.x + 16.0, field.cy() - 15.0, 30.0, 30.0));
        let mut right = field.right() - 8.0;
        let cross = rect(right - 38.0, field.y + 8.0, 38.0, 38.0);
        self.round_button(Id::Deed(3), cross, i::CROSS, 11.0, false, true);
        right = cross.x - 8.0;
        let file = self.apps.exe(&app).is_some();
        // Shorter than in the menu: the name of the app has to stay readable beside them.
        let pin = if self.pinned(&app) { (i::UNPIN, "Unpin") } else { (i::PIN, "Pin to dock") };
        let all = [(2, (i::FOLDER, "Open folder"), file), (1, (i::SHIELD, "As administrator"), file), (0, pin, true)];
        for (n, (glyph, word), there) in all {
            if !there {
                continue;
            }
            let wide = self.g.width(word, 13.0, 600).ceil() + 48.0;
            let r = rect(right - wide, field.y + 8.0, wide, 38.0);
            let id = Id::Deed(n);
            let (hot, down) = self.feel(&id);
            let (back, ink) = if n == 0 { (t.accent, t.on_accent) } else { (t.higher.mix(t.held, hot), t.text.mix(t.on_held, hot)) };
            self.g.fill(r.inset(down * 2.0, down), lerp(19.0, 13.0, down.max(if n == 0 { hot } else { 0.0 })), back);
            self.g.icon(glyph, (r.x + 22.0, r.cy()), 14.0, ink);
            self.g.text(word, rect(r.x + 36.0, r.y, wide - 42.0, r.h), 13.0, 600, ink, Left);
            self.spot(&id, r);
            right = r.x - 8.0;
        }
        let name = self.name(&app);
        self.g.text(&name, rect(field.x + 58.0, field.y, (right - field.x - 66.0).max(1.0), field.h), 15.0, 600, t.text, Left);
        self.g.alpha = was;
    }
}
