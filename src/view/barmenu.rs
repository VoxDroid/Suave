//! The menu of the bar and the list of keyboard layouts, in what swells out of the bar.
use super::*;
use crate::shell::barmenu::Deed;
use crate::shell::dock::layout::{self, Row};

/// From how far within the bar the lines come.
const FROM: f32 = 8.0;

impl Shell {
    pub(super) fn draw_bar_menu(&mut self) {
        if self.menu.h.x < 1.0 {
            return;
        }
        let t = self.theme;
        let b = self.barmenu_box();
        let (bar, screen) = (self.bar_at, self.screen());
        // The contents come out of the bar, and go back into it.
        self.g.clip(bar.toward(b, 12.0), 28.0);
        let spots = self.spots.len();
        let (w, h) = self.barmenu_size();
        let across = if bar.upright() { self.menu.h.x } else { self.menu.w.x };
        self.grown(bar.point(screen, self.menu.x.x, self.bar()), across, w, self.menu.come.x);
        let (long, deep) = bar.turn(w, h);
        let r = bar.rect(screen, self.menu.x.x - long / 2.0, long, self.bar(), deep);
        let rows = self.barmenu_rows();
        let places: Vec<Rect> = layout::places_in(&rows, w).into_iter().map(|p| p.moved(r.x.round(), r.y.round())).collect();
        let come = self.menu.come.x;
        let (dx, dy) = bar.inward();
        let from = (-dx * FROM, -dy * FROM);
        let sel = self.menu.sel.and_then(|s| rows.iter().position(|r| *r == s));
        self.part(come, 0, from);
        self.glide(sel.map(|i| places[i]), 13.0, t.raised);
        for (k, (row, r)) in rows.iter().copied().zip(places).enumerate() {
            self.part(come, k / 2, from);
            if row.chooses() {
                self.spot(&Id::Row(row), r);
            }
            let down = if row.chooses() { self.feel(&Id::Row(row)).1 } else { 0.0 };
            match row {
                Row::Bar(deed) => {
                    let (glyph, word) = deed_words(deed);
                    self.g.icon(glyph, (r.x + 20.0, r.cy() + down), 15.0, t.text);
                    let words = rect(r.x + 42.0, r.y + down, r.w - 72.0, r.h);
                    self.g.text(word, words, 13.5, 500, t.text, Left);
                    if deed == Deed::Quiet && self.prefs.quiet {
                        self.g.icon(i::CHECK, (r.right() - 18.0, r.cy()), 13.0, t.accent);
                    }
                }
                Row::Tongue(n) => {
                    let Some(tongue) = self.items.tongues.get(n).cloned() else { continue };
                    let on = self.tongue_now().is_some_and(|now| now.id == tongue.id);
                    let ink = if on { t.accent } else { t.text };
                    self.g.text(&tongue.short, rect(r.x + 4.0, r.y + down, 34.0, r.h), 12.5, 700, ink, Centre);
                    let wide = r.w - 46.0 - 30.0;
                    self.g.text(&tongue.name, rect(r.x + 44.0, r.y + 6.0 + down, wide, 18.0), 13.5, 500, ink, Left);
                    self.g.text(&tongue.keys, rect(r.x + 44.0, r.y + 23.0 + down, wide, 15.0), 11.5, 500, t.dim, Left);
                    if on {
                        self.g.icon(i::CHECK, (r.right() - 18.0, r.cy()), 13.0, t.accent);
                    }
                }
                _ => {}
            }
        }
        self.whole();
        self.g.unclip();
        if !self.menu.up {
            self.spots.truncate(spots);
        }
    }
}

fn deed_words(deed: Deed) -> (char, &'static str) {
    match deed {
        Deed::TaskManager => (i::MONITOR, "Task Manager"),
        Deed::Settings => (i::GEAR, "Settings"),
        Deed::Terminal => (i::TERMINAL, "Terminal"),
        Deed::Explorer => (i::FOLDER, "File Explorer"),
        Deed::Run => (i::RUN, "Run"),
        Deed::Devices => (i::DEVICES, "Device Manager"),
        Deed::Disks => (i::DISK, "Disk Management"),
        Deed::Apps => (i::APP, "Installed apps"),
        Deed::Power => (i::POWER, "Power"),
        Deed::BarSettings => (i::TOP_BAR, "Bar settings"),
        Deed::ShowDesktop => (i::SCREEN, "Show desktop"),
        Deed::Quiet => (i::QUIET, "Do not disturb"),
    }
}
