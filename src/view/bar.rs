//! The bar: the mark, the desktops, the pill with the time and the music around it, and what is on at the right.
use super::*;
use crate::base::date::clock;
use std::f32::consts::TAU;

/// Room for one picture at the right end.
const SEAT: f32 = 34.0;
/// One bar of the music, with the air beside it.
const BEAT: f32 = 6.0;

impl Shell {
    /// `up`: how far it still is above its place.
    pub(super) fn draw_bar(&mut self, up: f32) {
        let seen = self.veil.0;
        if seen < 0.01 {
            if self.beams() {
                // Nothing may be left hanging in the air.
                self.veil.0 = 0.0;
                self.sway(up);
            }
            return;
        }
        self.g.alpha = seen;
        self.g.shifted((0.0, 0.0), 1.0, (0.0, up));
        let t = self.theme;
        let c = self.g.w / 2.0;

        // The mark opens the search.
        let r = rect(11.0, 5.0, 34.0, 34.0);
        let (hot, down) = self.feel(&Id::Logo);
        let on = self.start_in.x;
        self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(17.0, 11.0, on), t.raised.faint(hot).mix(t.accent, on));
        self.g.mark(r.inset(8.5 + down, 8.5 + down), t.accent.mix(t.on_accent, on));
        self.spot(&Id::Logo, rect(0.0, 0.0, 49.0, BAR));

        // Desktops, and one more that does not exist yet. The pill grows for a new one.
        const STEP: f32 = 28.0;
        let n = self.desks.0;
        let many = self.anim(&Id::NewDesk, 2, n as f32, false);
        let pill = rect(55.0, 8.0, (many + 1.0) * STEP + 4.0, 28.0);
        self.g.fill(pill, 14.0, t.raised);
        let at = |i: f32| pill.x + 2.0 + i * STEP + STEP / 2.0;
        let (a, b) = (self.lead.x.min(self.trail.x), self.lead.x.max(self.trail.x));
        self.g.fill(rect(at(a) - 10.0, 12.0, at(b) - at(a) + 20.0, 20.0), 10.0, t.accent);
        for i in 0..n {
            let id = Id::Desk(i);
            let (hot, _) = self.feel(&id);
            let near = 1.0 - (at(i as f32) - at((a + b) / 2.0)).abs().min(STEP) / STEP;
            let s = (7.0 + hot * 2.5) * (many - i as f32).clamp(0.0, 1.0);
            self.g.fill(rect(at(i as f32) - s / 2.0, 22.0 - s / 2.0, s, s), s / 2.0, t.dim.mix(t.on_accent, near));
            self.spot(&id, rect(at(i as f32) - STEP / 2.0, 0.0, STEP, BAR));
        }
        let (hot, _) = self.feel(&Id::NewDesk);
        self.g.icon(i::PLUS, (at(many), 22.0), 10.0 + hot * 2.0, t.dim.mix(t.text, hot));
        self.spot(&Id::NewDesk, rect(at(many) - STEP / 2.0, 0.0, STEP, BAR));

        // The window in front. It keeps clear of the music.
        let waves = lerp(40.0, crate::ear::BANDS as f32 * BEAT + 36.0, if self.prefs.music == crate::prefs::Music::Bars { self.music_in.x } else { 0.0 });
        self.plate = rect(pill.right() + 16.0, 0.0, (c - self.island_w / 2.0 - pill.right() - waves).clamp(60.0, 420.0), BAR);
        self.headline();

        self.island();
        let end = self.status();
        self.sea = (pill.right() + 76.0, end - 6.0);
        if self.beams() {
            self.sway(up);
        } else {
            self.music(self.sea);
        }
        self.whole();
    }

    /// Does Windows show the bars? For pictures of the shell they have to be painted.
    pub fn beams(&self) -> bool {
        (!self.discreet || self.humming_only) && self.g.back.bars.is_some()
    }
    /// The boxes in which its bars move, if they are there at all. They touch neither the edge of the bar nor anything else in it.
    pub(super) fn music_strips(&self) -> Vec<Rect> {
        if self.beams() || self.prefs.music != crate::prefs::Music::Bars || self.music_in.x < 0.01 {
            return vec![];
        }
        let from = self.pill_w.x.max(self.island_w) / 2.0 + 10.0;
        let (c, wide) = (self.g.w / 2.0, self.levels.len() as f32 * BEAT);
        let cut = |l: f32, r: f32| rect(l.max(self.sea.0 - 2.0), 7.0, r.min(self.sea.1 + 2.0) - l.max(self.sea.0 - 2.0), 30.0);
        [cut(c - from - wide, c - from), cut(c + from, c + from + wide)].into_iter().filter(|r| r.w > 0.0).collect()
    }
    /// How much of the music is seen: it makes way for whatever comes out of the pill.
    fn tuned(&self) -> f32 {
        let out = self.home_in.x.max(self.sheet.coming.x).max(self.ending.coming.x).max(self.song_in.x).max(self.switch_in.x);
        self.music_in.x * (1.0 - out * 2.0).max(0.0)
    }
    /// The music, from the pill outwards: the bass next to it, the treble at the ends.
    /// `room`: from the desktops to the first icon.
    pub(super) fn music(&mut self, room: (f32, f32)) {
        let shown = self.tuned();
        if self.prefs.music != crate::prefs::Music::Bars || shown < 0.01 {
            return;
        }
        let a = self.g.alpha;
        for k in 0..self.levels.len() {
            let (h, seen) = self.beam(k, shown);
            self.g.alpha = a * seen;
            for r in self.stands(k, room).into_iter().flatten() {
                self.g.fill(r.centred(3.0, h), 1.5, self.theme.accent);
            }
        }
        self.g.alpha = a;
    }
    /// How high one bar of the music is, and how visible.
    fn beam(&self, k: usize, shown: f32) -> (f32, f32) {
        let far = k as f32 / self.levels.len() as f32;
        (3.0 + self.levels[k].x * 25.0, smooth(shown * 2.0 - far) * (1.0 - far * far * 0.8))
    }
    /// Its two places at full height, left and right of the pill; none where something else has the room.
    fn stands(&self, k: usize, room: (f32, f32)) -> [Option<Rect>; 2] {
        let from = self.pill_w.x.max(self.island_w) / 2.0 + 10.0;
        [-1.0, 1.0].map(|side| {
            let x = self.g.w / 2.0 + side * (from + k as f32 * BEAT + 1.5);
            (x >= room.0 && x <= room.1).then(|| rect(x - 1.5, BAR / 2.0 - 14.0, 3.0, 28.0))
        })
    }
    /// Let Windows show the bars as they are now. `up`: how far the whole bar is above its place. Costs next to nothing, and nothing
    /// at all for bars that have not changed.
    pub fn sway(&mut self, up: f32) {
        let shown = if self.prefs.music == crate::prefs::Music::Bars { self.tuned() } else { 0.0 };
        let (room, k, accent, veil) = (self.sea, self.g.scale, self.theme.accent, self.veil.0);
        let all: Vec<_> = (0..self.levels.len()).map(|n| (self.beam(n, shown), self.stands(n, room))).collect();
        let Some(bars) = &mut self.g.back.bars else { return };
        if self.swayed.0 != accent {
            self.swayed.0 = accent;
            let _ = bars.colour(accent);
        }
        for (n, ((h, seen), at)) in all.into_iter().enumerate() {
            for (side, r) in at.into_iter().enumerate() {
                let i = n * 2 + side;
                let r = r.map(|r| rect(((r.x) * k).round(), ((r.y + up) * k).round(), (r.w * k).round(), (r.h * k).round()));
                let place = r.unwrap_or(rect(-99.0, -99.0, 3.0, 28.0));
                let _ = bars.set(i, place, h * k, if r.is_some() { seen * veil } else { 0.0 });
                if self.swayed.1.len() <= i {
                    self.swayed.1.push(Rect::default());
                }
                if self.swayed.1[i] != place {
                    self.swayed.1[i] = place;
                    let _ = bars.stand(i, place);
                }
            }
        }
    }

    pub(super) fn island(&mut self) {
        const SIZES: (f32, f32) = (16.0, 13.5);
        let t = self.theme;
        let c = self.g.w / 2.0;
        let today = self.today();
        let now = clock(self.now, self.clock24);
        let date = if self.prefs.date { format!("{} {} {}", DAYS[today.weekday()], today.d, &MONTHS[today.m as usize - 1][..3]) } else { String::new() };
        let a = self.g.width(&now, SIZES.0, 700);
        let b = if date.is_empty() { 0.0 } else { self.g.width(&date, SIZES.1, 500) + 9.0 };
        let playing = self.track.as_ref().is_some_and(|t| t.playing);
        // Everything keeps its place in the middle while the picture of the song comes and goes.
        let art = self.anim(&Id::Play, 7, playing as u8 as f32, false) * (1.0 - self.home_in.x);
        let tick = self.planner.drawn.0.clone();
        let c_tick = tick.as_ref().map_or(0.0, |k| self.tick_width(k));
        if tick.is_some() {
            self.planner.faded = tick.clone();
        }
        let goal = (playing as u8 as f32 * 32.0 + a + b + c_tick + 32.0).round();
        if (goal - self.island_w).abs() > 0.5 {
            self.island_w = goal;
            self.settle();
        }
        let was = self.g.alpha;
        self.g.alpha = was * (1.0 - self.song_in.x.max(self.switch_in.x) * 2.2).max(0.0);
        let shown = self.g.alpha;
        // It makes room and gives it back in one glide, also when it needs a digit less.
        let room = self.anim(&Id::Tick, 2, c_tick / 100.0, false) * 100.0;
        if room == 0.0 {
            self.planner.faded = None;
        }
        let wide = art * 32.0 + a + b + room + 32.0;
        let r = rect(c - wide / 2.0, 5.0, wide, 34.0);
        let (hot, down) = self.feel(&Id::Island);
        self.g.fill(r.inset(down * 2.0, down * 1.5), 17.0, t.raised.faint(hot * (1.0 - self.home_in.x)));
        let x = r.x + 16.0;
        // Only once there is room for it, or it would lie on the time.
        let seen = (art * 2.0 - 1.0).max(0.0);
        if seen > 0.01 {
            self.g.alpha = shown * seen;
            let s = 24.0 * lerp(0.6, 1.0, seen);
            self.art(rect(x + 6.0 - s / 2.0, 22.0 - s / 2.0, s, s), 8.0, 13.0);
            self.g.alpha = shown;
        }
        let x = x + art * 32.0;
        self.rolling("clock", &now, rect(x, 0.0, a + 2.0, BAR), SIZES.0, 700, t.text);
        if !date.is_empty() {
            // On the same line as the clock, not in the same middle: they are read as one.
            self.turning("date", &date, true, rect(x + a + 9.0, (SIZES.0 - SIZES.1) * 0.35, b + 2.0, BAR), SIZES.1, 500, t.dim, Left);
        }
        self.spot(&Id::Island, rect(r.x, 0.0, r.w, BAR + if self.song.is_some() { SONG.1 } else { 0.0 }));
        if let Some(k) = self.planner.faded.clone() {
            let from = x + a + b;
            let wide = self.tick_width(&k);
            self.g.alpha = shown * smooth(room / wide * 2.0 - 1.0);
            self.draw_tick(&k, from);
            if tick.is_some() {
                self.planner.seat = rect(from + 8.0, 7.0, wide - 6.0, 30.0);
                self.spot(&Id::Tick, rect(from + 8.0, 0.0, wide - 2.0, BAR));
            }
        }
        self.g.alpha = was;
    }

    pub(super) fn headline(&mut self) {
        let title = self.title();
        let new = std::mem::replace(&mut self.titled, self.before) != self.before;
        self.turning("title", &title, new, self.plate, 13.0, 500, self.theme.dim, Left);
    }
    /// Says where it begins.
    fn status(&mut self) -> f32 {
        let t = self.theme;
        let n = &self.net;
        let net = if !n.online {
            i::OFFLINE
        } else if n.wireless {
            i::WIFI[(n.bars.clamp(1, 4) - 1) as usize]
        } else {
            i::CABLE
        };
        let mut seats = vec![(Page::Net, net)];
        if n.bluetooth == Some(true) {
            seats.push((Page::Blue, i::BLUETOOTH));
        }
        seats.push((Page::Sound, self.speaker()));
        if self.whole.on || !self.whole.news.is_empty() {
            seats.push((Page::News, i::BELL));
        }
        seats.push((Page::Main, i::SLIDERS));
        let left = self.g.w - 9.0 - seats.len() as f32 * SEAT;
        let seat = |k: usize| rect(left + k as f32 * SEAT, 5.0, SEAT, SEAT);
        // The light under them glides to the page that is open.
        let on = self.quick_in.x;
        let here = seats.iter().position(|s| s.0 == self.page).unwrap_or(seats.len() - 1);
        let goal = seat(here).cx();
        if on < 0.02 {
            self.tab.set(goal);
        } else if self.tab.goal != goal {
            self.tab.go(goal);
            self.touch();
        }
        let tab = self.tab.x;
        for (k, (page, _)) in seats.iter().enumerate() {
            let (hot, down) = self.feel(&Id::Status(*page));
            self.g.fill(seat(k).inset(1.0 + down * 1.5, down * 1.5), 17.0, t.raised.faint(hot));
        }
        // Above the shade of the pointer, which mostly rests on what was just clicked.
        self.g.fill(rect(tab - SEAT / 2.0, 5.0, SEAT, SEAT), lerp(17.0, 11.0, on), t.accent.faint(on));
        for (k, (page, glyph)) in seats.into_iter().enumerate() {
            let near = (1.0 - (seat(k).cx() - tab).abs() / SEAT).clamp(0.0, 1.0) * on;
            self.g.icon(glyph, seat(k).middle(), 16.0, t.text.mix(t.on_accent, near));
            if page == Page::News {
                let some = self.anim(&Id::News, 4, (self.whole.unseen > 0) as u8 as f32, false);
                let (x, y) = seat(k).middle();
                self.g.fill(rect(x + 7.0 - 3.5 * some, y - 7.0 - 3.5 * some, 7.0 * some, 7.0 * some), 3.5, t.accent.mix(t.on_accent, near));
            }
            let end = if page == Page::Main { 9.0 } else { 0.0 };
            self.spot(&Id::Status(page), Rect { y: 0.0, h: BAR, w: SEAT + end, ..seat(k) });
        }
        let mut left = left;
        if self.prefs.meters {
            let x = left - 8.0 - 2.0 * 32.0;
            left = x;
            self.rings = x;
            self.meters(x);
            self.spot(&Id::Load, rect(x, 0.0, 64.0, BAR));
        }
        // The pill keeps its place, also when it gets longer for the music. One icon less, for the arrow.
        let free = left - 6.0 - (self.g.w + self.island_w.max(200.0)) / 2.0 - 12.0;
        let room = Some(((free / super::whole::TRAY).max(0.0) as usize).saturating_sub(1));
        if self.whole.room != room {
            self.whole.room = room;
            self.settle();
        }
        self.draw_tray(left - 6.0)
    }
    pub(super) fn meters(&mut self, x: f32) {
        let (hot, _) = self.feel(&Id::Load);
        self.g.fill(rect(x, 5.0, 64.0, 34.0), 17.0, self.theme.raised.faint(hot));
        for (k, (v, glyph)) in [(self.cpu.x, i::CHIP), (self.memory.x, i::MEMORY)].into_iter().enumerate() {
            self.gauge((x + 17.0 + k as f32 * 30.0, 22.0), v, glyph);
        }
    }
    /// A ring that fills up, around a small picture of what it is about.
    fn gauge(&mut self, c: (f32, f32), v: f32, glyph: char) {
        const R: f32 = 10.5;
        let t = self.theme;
        self.g.ring(rect(c.0 - R, c.1 - R, R * 2.0, R * 2.0), R, 2.5, t.higher);
        let steps = (v.clamp(0.0, 1.0) * 48.0).ceil() as usize;
        let p: Vec<(f32, f32)> = (0..=steps).map(|k| (k as f32 / 48.0).min(v) * TAU).map(|a| (c.0 + a.sin() * R, c.1 - a.cos() * R)).collect();
        self.g.line(&p, 2.5, t.accent);
        self.g.icon(glyph, c, 10.0, t.dim);
    }
}
