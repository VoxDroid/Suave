//! The month beside the music: days that light up, can be chosen and marked from one to another, dots under those that hold
//! something, and out to the months and years and back in.
use super::*;
use crate::base::colour::Colour;
use crate::base::date::Date;
use crate::prefs::MonthSize;
use crate::theme::{hue, oklch};

/// Where the weekday names and the first week stand below the top.
const NAMES: f32 = 36.0;
const GRID: f32 = 60.0;
/// The column of the week numbers.
const WEEKS: f32 = 21.0;

/// How a grid of days lies.
#[derive(Clone, Copy)]
struct Grid {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    large: bool,
}
impl Grid {
    fn cell(&self, k: usize) -> Rect {
        rect(self.x + (k % 7) as f32 * self.w, self.y + (k / 7) as f32 * self.h, self.w, self.h)
    }
    /// The light on a day, in the middle of its cell.
    fn light(&self, col: f32, row: f32) -> Rect {
        let (w, h) = if self.large { (36.0, 36.0) } else { (28.0, 26.0) };
        let w = f32::min(w, self.w - 1.0);
        rect(self.x + col * self.w + (self.w - w) / 2.0, self.y + row * self.h + (self.h - h) / 2.0, w, h)
    }
}

impl Shell {
    /// The colour of a calendar: 1 one's own, 2 and on those of others, 7 a task. All of them of the family of the accent.
    pub(super) fn calendar_colour(&self, n: u8) -> Colour {
        let t = self.theme;
        match n {
            0 | 1 => t.accent,
            7 => t.dim,
            n => {
                let turn = [75.0, 150.0, 215.0, 285.0, 35.0][usize::from(n - 2) % 5];
                oklch(if self.dark { 0.80 } else { 0.55 }, 0.12, (hue(t.accent) + turn) % 360.0)
            }
        }
    }
    pub(super) fn calendar(&mut self, r: Rect) {
        self.spot(&Id::Month, r);
        self.calendar_head(r);
        let z = self.diary.zoom.x.clamp(0.0, 2.0);
        if z <= 0.001 {
            return self.days_of(r);
        }
        // Between two levels the inner one shrinks into its cell of the outer one, which comes from around it.
        let from = (z.ceil() as usize).saturating_sub(1).min(1);
        let f = z - from as f32;
        let moving = f < 0.999;
        if moving {
            self.g.clip(r.inset(-4.0, -4.0), 14.0);
        }
        let at = {
            let shown = self.shown_month();
            let k = if from == 0 { usize::from(shown.m) - 1 } else { shown.y.rem_euclid(12) as usize };
            Self::big_cell(r, k).middle()
        };
        let a = self.g.alpha;
        let (spots, tracks) = (self.spots.len(), self.tracks.len());
        let inner = smooth(1.0 - f * 1.9);
        if inner > 0.01 {
            self.g.alpha = a * inner;
            let was = self.g.zoom(at, lerp(1.0, 0.3, smooth(f)));
            if from == 0 {
                self.days_of(r);
            } else {
                self.months_of(r, 1);
            }
            self.g.back_to(was);
            // What is going takes no clicks.
            self.spots.truncate(spots);
            self.tracks.truncate(tracks);
        }
        let outer = smooth(f * 1.9 - 0.7);
        if outer > 0.01 {
            self.g.alpha = a * outer;
            let was = self.g.zoom(at, lerp(2.4, 1.0, smooth(f)));
            self.months_of(r, from as u8 + 1);
            self.g.back_to(was);
        }
        self.g.alpha = a;
        if moving {
            self.g.unclip();
        }
    }
    fn calendar_head(&mut self, r: Rect) {
        let t = self.theme;
        let today = self.today();
        let shown = self.shown_month();
        let head = rect(r.x, r.y, r.w, 28.0);
        self.round_button(Id::MonthBack, rect(head.right() - 2.0 - 60.0, head.y, 28.0, 28.0), i::LEFT, 10.0, false, true);
        self.round_button(Id::MonthOn, rect(head.right() - 2.0 - 28.0, head.y, 28.0, 28.0), i::RIGHT, 10.0, false, true);
        // The way back shows only when it leads somewhere.
        let away = self.month != 0;
        let seen = self.anim(&Id::ToToday, 2, away as u8 as f32, false);
        let chip = rect(head.right() - 2.0 - 60.0 - 50.0, head.y + 3.0, 46.0, 22.0);
        let level = self.diary.level;
        let title = |month: &str| match level {
            0 if shown.y == today.y => month.to_string(),
            0 => format!("{month} {}", shown.y),
            1 => shown.y.to_string(),
            _ => {
                let first = shown.y - shown.y.rem_euclid(12);
                format!("{first} \u{2013} {}", first + 11)
            }
        };
        let room = chip.x - 8.0 - (head.x + 8.0);
        let full = MONTHS[shown.m as usize - 1];
        let mut words = title(full);
        if self.g.width(&words, 16.0, 700) > if away { room } else { room + 46.0 } {
            words = title(&full[..3]);
        }
        let wide = self.g.width(&words, 16.0, 700).ceil().min(r.w - 70.0);
        let id = Id::MonthName;
        let (hot, down) = self.feel(&id);
        let back = rect(head.x, head.y, wide + 16.0, head.h);
        self.g.fill(back.inset(down * 1.5, down * 1.5), 14.0, t.raised.faint(hot));
        // The first letter stands where the digits below it stand.
        self.turning("calendar", &words, true, rect(head.x + 8.0, head.y, wide + 4.0, head.h), 16.0, 700, t.text, Left);
        self.spot(&id, back);
        if seen > 0.01 {
            let (hot, down) = self.feel(&Id::ToToday);
            let a = self.g.alpha;
            self.g.alpha = a * seen;
            self.g.fill(chip.inset(down, down), 11.0, t.raised.mix(t.higher, hot));
            self.g.text("Today", chip, 11.5, 600, t.text, Centre);
            self.g.alpha = a;
            if away {
                self.spot(&Id::ToToday, chip.inset(0.0, -3.0));
            }
        }
    }
    /// The weekday names and the weeks of the month that is shown, sliding when it turns.
    fn days_of(&mut self, r: Rect) {
        let t = self.theme;
        let large = self.prefs.month_size == MonthSize::Large;
        let weeks = if self.prefs.week_numbers { WEEKS } else { 0.0 };
        let grid = Grid { x: r.x + weeks, y: r.y + GRID, w: (r.w - weeks) / 7.0, h: if large { 40.0 } else { 28.0 }, large };
        let first_day = self.first_day();
        if self.prefs.weekend {
            for col in 0..7 {
                if (first_day + col) % 7 >= 5 {
                    let band = rect(grid.x + col as f32 * grid.w + 2.0, r.y + NAMES - 1.0, grid.w - 4.0, GRID - NAMES + 6.0 * grid.h + 2.0);
                    self.g.fill(band, 13.0, t.raised.faint(0.6));
                }
            }
        }
        for col in 0..7 {
            let d = DAYS[(first_day + col) % 7];
            self.g.text(&d[..1], rect(grid.x + col as f32 * grid.w, r.y + NAMES, grid.w, 20.0), 12.0, 600, t.dim, Centre);
        }
        let p = self.month_in.x;
        let way = (self.month - self.month_was).signum() as f32;
        let a = self.g.alpha;
        let today = self.today();
        for (n, seen, off, now) in [(self.month_was, smooth(1.0 - p * 1.8), -26.0 * way * p, false), (self.month, smooth(p * 1.6 - 0.6), 26.0 * way * (1.0 - p), true)] {
            if seen < 0.01 {
                continue;
            }
            self.g.alpha = a * seen;
            let was = self.g.moved(off);
            self.month_grid(today.first_of(n), grid, r, now);
            self.g.back_to(was);
        }
        self.g.alpha = a;
    }
    /// One month. `live`: the one that is meant, which takes clicks and has the lights.
    fn month_grid(&mut self, first: Date, grid: Grid, r: Rect, live: bool) {
        let t = self.theme;
        let today = self.today();
        let start = first.week_from(self.first_day());
        let dots = self.day_dots(start);
        let at = |d: Date| usize::try_from(d.number() - start.number()).ok().filter(|k| *k < 42);
        let around = self.prefs.around;
        let has = |d: Date| d.m == first.m || around;
        let chosen = self.diary.chosen.filter(|_| live);
        let span = self.diary.span().filter(|_| live);
        // The span that is marked lies under all, a band through each of its weeks.
        if let Some((a, b)) = span {
            let (from, to) = ((a.number() - start.number()).max(0), (b.number() - start.number()).min(41));
            for row in 0..6 {
                let (x, y) = (from.max(row * 7), to.min(row * 7 + 6));
                if x <= y {
                    let band = grid.light((x % 7) as f32, row as f32);
                    let end = grid.light((y % 7) as f32, row as f32);
                    self.g.fill(rect(band.x, band.y, end.right() - band.x, band.h), band.h / 2.0, t.held.faint(0.6));
                }
            }
            for d in [a, b] {
                if let Some(k) = at(d) {
                    self.g.fill(grid.light((k % 7) as f32, (k / 7) as f32), 13.0, t.held);
                }
            }
        }
        // The light on the chosen day glides to it.
        let mut lit = None;
        if let Some(k) = chosen.filter(|_| span.is_none()).and_then(at) {
            let goal = [(k % 7) as f32, (k / 7) as f32];
            let marked = std::mem::replace(&mut self.diary.marked, true);
            let mut sent = false;
            for (s, g) in self.diary.mark.iter_mut().zip(goal) {
                if !marked {
                    s.set(g);
                } else if s.goal != g {
                    s.go(g);
                    sent = true;
                }
            }
            if sent {
                self.touch();
            }
            let light = grid.light(self.diary.mark[0].x, self.diary.mark[1].x);
            self.g.fill(light, 13.0, t.held);
            lit = Some(light);
        }
        for k in 0..42usize {
            let d = start.plus(k as i64);
            if !has(d) {
                continue;
            }
            let c = grid.cell(k);
            let id = Id::Day(d.number());
            let light = grid.light((k % 7) as f32, (k / 7) as f32);
            let is_today = d == today;
            // Only the days somebody has been to keep a spring for it.
            let pointed = live && (self.hot.as_ref() == Some(&id) && self.mouse.is_some() || self.anims.contains_key(&(id.clone(), 0)));
            let (hot, down) = if pointed { self.feel(&id) } else { (0.0, 0.0) };
            let pulled_over = self.diary.grab.as_ref().is_some_and(|g| g.pulled) && self.hot.as_ref() == Some(&id) && live;
            if is_today {
                self.g.fill(light.inset(down, down), 13.0, t.accent);
                if chosen == Some(d) {
                    self.g.ring(light.inset(-1.75, -1.75), 15.0, 1.5, t.accent);
                }
            } else if hot > 0.01 {
                self.g.fill(light.inset(down, down), 13.0, t.higher.faint(hot * if chosen == Some(d) || span.is_some() { 0.45 } else { 1.0 }));
            }
            if pulled_over {
                self.g.ring(light.inset(0.75, 0.75), 12.0, 1.5, t.accent);
            }
            // While the light passes over a number, the number stays readable on it.
            let under = lit.map_or(0.0, |l: Rect| (1.0 - ((l.cx() - c.cx()) / grid.w).abs()).clamp(0.0, 1.0) * (1.0 - ((l.cy() - c.cy()) / grid.h).abs()).clamp(0.0, 1.0));
            let marked = span.is_some_and(|(a, b)| (a..=b).contains(&d));
            let base = if d.m == first.m { t.text } else { t.dim.faint(0.45) };
            let base = if self.prefs.weekend && d.weekday() >= 5 && d.m == first.m { t.dim } else { base };
            let col = if is_today { t.on_accent } else { base.mix(t.on_held, if marked { 1.0 } else { under }) };
            let size = if grid.large { 15.0 } else { 13.0 };
            self.g.text(&d.d.to_string(), c, size, if is_today || chosen == Some(d) { 700 } else { 500 }, col, Centre);
            let under_it = dots[k];
            let many = under_it.iter().filter(|n| **n > 0).count();
            let y = c.cy() + if grid.large { 11.0 } else { 7.5 };
            for (j, n) in under_it.into_iter().filter(|n| *n > 0).enumerate() {
                let x = c.cx() + (j as f32 - (many as f32 - 1.0) / 2.0) * 5.0 - 1.5;
                let ink = if is_today { t.on_accent } else { self.calendar_colour(n) };
                self.g.fill(rect(x, y, 3.0, 3.0), 1.5, if d.m == first.m { ink } else { ink.faint(0.45) });
            }
            if live {
                self.spot(&id, c);
            }
        }
        if self.prefs.week_numbers {
            // Every row has one Thursday, and the week of that is the week of the row.
            let thursday = (10 - self.first_day()) % 7;
            for row in 0..6 {
                let week = start.plus((row * 7 + thursday) as i64).week();
                let box_ = rect(r.x, grid.y + row as f32 * grid.h, WEEKS, grid.h);
                self.g.text(&week.to_string(), box_, 10.5, 600, t.dim.faint(0.75), Centre);
            }
        }
    }
    /// The cell of one of the twelve months or years.
    fn big_cell(r: Rect, k: usize) -> Rect {
        let h = (r.h - NAMES) / 4.0;
        let w = r.w / 3.0;
        rect(r.x + (k % 3) as f32 * w, r.y + NAMES + (k / 3) as f32 * h, w, h)
    }
    /// The months of a year (1) or twelve years (2).
    fn months_of(&mut self, r: Rect, level: u8) {
        let t = self.theme;
        let shown = self.shown_month();
        let today = self.today();
        for k in 0..12usize {
            let cell = Self::big_cell(r, k);
            let (words, now, on) = if level == 1 {
                (MONTHS[k][..3].to_string(), shown.y == today.y && k + 1 == usize::from(today.m), k + 1 == usize::from(shown.m))
            } else {
                let y = shown.y - shown.y.rem_euclid(12) + k as i32;
                (y.to_string(), y == today.y, y == shown.y)
            };
            let id = Id::Cell(k);
            let (hot, down) = self.feel(&id);
            let light = cell.centred((cell.w - 10.0).min(68.0), (cell.h - 10.0).min(34.0));
            let o = self.anim(&id, 2, on as u8 as f32, false);
            if now {
                self.g.fill(light.inset(down, down), light.h / 2.0, t.accent);
            } else {
                self.g.fill(light.inset(down, down), light.h / 2.0, t.raised.mix(t.higher, hot).mix(t.held, o).faint(hot.max(o)));
            }
            let ink = if now { t.on_accent } else { t.text.mix(t.on_held, o) };
            self.g.text(&words, cell, 13.5, 600, ink, Centre);
            if level == self.diary.level {
                self.spot(&id, cell);
            }
        }
    }
}
