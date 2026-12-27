//! The pill, grown: the song, and beside it the month, the list or the timer. All of one height, on whole pixels.
use super::planner::RAIL;
use super::*;

const EDGE: f32 = 28.0;
const TALL: f32 = 228.0;
const MIDDLE: f32 = 220.0;
/// A day of the calendar.
const DAY: (f32, f32) = (32.0, 28.0);

fn time(s: f64) -> String {
    let s = s.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Shell {
    pub(super) fn draw_home(&mut self) {
        let p = self.home_in.x;
        if p < 0.01 {
            return;
        }
        let t = self.theme;
        let (x0, y0) = self.home_at();
        let from = (0.0, -6.0);
        self.g.clip(self.hanging(self.pill_w.x, 10.0), 32.0);
        self.grown(self.anchor(), self.hung_wide(), HOME_W, p);
        let spots = self.spots.len();

        self.part(p, 0, from);
        let art = rect(x0 + EDGE, y0, TALL, TALL);
        self.art(art, 36.0, 52.0);

        let track = self.track.clone();
        let (title, artist) = track.as_ref().map_or(("Nothing is playing", "Music shows up here"), |t| (t.title.as_str(), t.artist.as_str()));
        let r = rect(art.right() + 24.0, y0, MIDDLE, 0.0);
        self.part(p, 1, from);
        self.turning("song", title, true, rect(r.x, y0 + 2.0, r.w, 28.0), 20.0, 700, t.text, Left);
        self.turning("artist", artist, true, rect(r.x, y0 + 32.0, r.w, 22.0), 14.0, 500, t.dim, Left);
        self.part(p, 2, from);
        self.draw_song_strip();
        self.part(p, 3, from);
        let c = rect(r.x, y0 + TALL - 48.0, r.w, 48.0).split(3, 8.0);
        let playing = track.as_ref().is_some_and(|t| t.playing);
        self.round_button(Id::Previous, c[0], i::PREVIOUS, 16.0, false, track.as_ref().is_some_and(|t| t.previous));
        self.round_button(Id::Play, c[1], if playing { i::PAUSE } else { i::PLAY }, 17.0, true, track.is_some());
        self.round_button(Id::Next, c[2], i::NEXT, 16.0, false, track.as_ref().is_some_and(|t| t.next));

        let rail = rect(r.x + MIDDLE + 16.0, y0, RAIL, TALL);
        self.rail(rail, p);
        self.pages(rect(rail.right() + 16.0, y0, DAY.0 * 7.0, TALL), p);
        self.whole();
        self.g.unclip();
        if self.open != Some(Panel::Home) {
            self.spots.truncate(spots);
        }
    }
    /// Where what is in the panel begins: its left edge, and the top of the picture of the song.
    fn home_at(&self) -> (f32, f32) {
        let b = self.pill_box_of(HOME_W, HOME_H);
        (b.x.round(), b.y + self.pad(8.0, HOME_H - TALL - 8.0))
    }
    /// What of the panel moves as long as the song plays: its spectrum, its line and the times below. Nothing else is in this box.
    pub(super) fn song_strip(&self) -> Rect {
        let (x, y) = self.home_at();
        rect(x + EDGE + TALL + 24.0 - 2.0, y + 62.0, MIDDLE + 4.0, 104.0)
    }
    pub(super) fn draw_song_strip(&mut self) {
        let r = self.song_strip();
        self.spectrum(rect(r.x + 2.0, r.y + 2.0, MIDDLE, 48.0));
        self.progress(rect(r.x + 2.0, r.y + 60.0, MIDDLE, 22.0));
    }
    fn spectrum(&mut self, r: Rect) {
        if self.song_music(r) {
            return;
        }
        let n = self.levels.len();
        let step = (r.w / n as f32).ceil();
        for k in 0..n {
            let h = 4.0 + (self.levels[k].x * self.prefs.lively).min(1.0) * (r.h - 4.0);
            let c = self.theme.higher.mix(self.theme.accent, (self.music_in.x * 1.4 - k as f32 / n as f32 * 0.4).clamp(0.0, 1.0));
            self.g.fill(rect(r.x + k as f32 * step, r.bottom() - h, 4.0, h), 2.0, c);
        }
    }
    /// A line that waves as loud as the music, up to where it has come. It can be pulled.
    fn progress(&mut self, r: Rect) {
        let t = self.theme;
        let (now, all) = self.track.as_ref().map_or((0.0, 0.0), |t| (t.now(), t.length));
        let known = all > 0.0 && now.is_finite();
        let part = self.seek.unwrap_or(if known { (now / all).clamp(0.0, 1.0) as f32 } else { 0.0 });
        if self.track.is_none() {
            return self.g.line(&[(r.x + 2.0, r.cy()), (r.right() - 2.0, r.cy())], 4.0, t.raised);
        }
        let (hot, down) = self.feel(&Id::Seek);
        let x = r.x + 2.0 + part * (r.w - 4.0);
        let loud = self.levels.iter().map(|l| l.x).sum::<f32>() / self.levels.len() as f32;
        let high = if self.waving() { 1.6 + loud * 6.0 } else { 0.0 } * (1.0 - down);
        if x - 7.0 > r.x + 2.0 {
            let mut p = vec![];
            let mut at = r.x + 2.0;
            while at < x - 7.0 {
                let ends = ((at - r.x) / 14.0).min((x - 7.0 - at) / 14.0).clamp(0.0, 1.0);
                p.push((at, r.cy() + (at * 0.24 - self.wave).sin() * high * ends));
                at += 2.0;
            }
            p.push((x - 7.0, r.cy()));
            self.g.line(&p, 4.0, t.accent);
        }
        if r.right() - 2.0 > x + 7.0 {
            self.g.line(&[(x + 7.0, r.cy()), (r.right() - 2.0, r.cy())], 4.0, t.higher);
        }
        let tall = r.h - 6.0 + hot * 4.0;
        self.g.fill(rect(x - 2.0, r.cy() - tall / 2.0, 4.0, tall), 2.0, t.accent);
        if known {
            let below = rect(r.x, r.bottom() + 2.0, r.w, 18.0);
            self.g.text(&time(part as f64 * all), below, 12.5, 500, t.dim, Left);
            self.g.text(&time(all), below, 12.5, 500, t.dim, Right);
            if self.track.as_ref().is_some_and(|t| t.seek) {
                self.spot(&Id::Seek, r.inset(0.0, -4.0));
                self.tracks.push((Id::Seek, r.x + 2.0, r.right() - 2.0));
            }
        }
    }
    pub(super) fn calendar(&mut self, r: Rect) {
        let t = self.theme;
        let today = self.today();
        let month = |n: i32| today.first_of(n);
        let head = rect(r.x, r.y, r.w, 28.0);
        // The first letter stands where the digits below it stand, and the last button ends where the last day ends.
        self.spot(&Id::Month, rect(r.x, r.y, r.w, r.h));
        self.round_button(Id::MonthBack, rect(head.right() - 2.0 - 60.0, head.y, 28.0, 28.0), i::LEFT, 10.0, false, true);
        self.round_button(Id::MonthOn, rect(head.right() - 2.0 - 28.0, head.y, 28.0, 28.0), i::RIGHT, 10.0, false, true);
        for k in 0..7 {
            let d = DAYS[(k + if self.monday { 0 } else { 6 }) % 7];
            self.g.text(&d[..1], rect(r.x + k as f32 * DAY.0, r.y + 36.0, DAY.0, 20.0), 12.0, 600, t.dim, Centre);
        }
        let p = self.month_in.x;
        let way = (self.month - self.month_was).signum() as f32;
        let (a, m) = (self.g.alpha, self.veil.1);
        for (n, seen, off) in [(self.month_was, smooth(1.0 - p * 1.8), -26.0 * way * p), (self.month, smooth(p * 1.6 - 0.6), 26.0 * way * (1.0 - p))] {
            if seen < 0.01 {
                continue;
            }
            self.g.alpha = a * seen;
            self.place(m + off, 0.0);
            let first = month(n);
            let year = if first.y == today.y { String::new() } else { format!(" {}", first.y) };
            self.g.text(&format!("{}{year}", MONTHS[first.m as usize - 1]), rect(head.x + 8.0, head.y, 150.0, head.h), 16.0, 700, t.text, Left);
            let start = first.week_start(self.monday);
            for k in 0..42 {
                let d = start.plus(k as i64);
                let c = rect(r.x + (k % 7) as f32 * DAY.0, r.y + 60.0 + (k / 7) as f32 * DAY.1, DAY.0, DAY.1);
                let now = d == today;
                if now {
                    self.g.fill(c.centred(28.0, 26.0), 13.0, t.accent);
                }
                let col = if now {
                    t.on_accent
                } else if d.m == first.m {
                    t.text
                } else {
                    t.dim.faint(0.45)
                };
                self.g.text(&d.d.to_string(), c, 13.0, if now { 700 } else { 500 }, col, Centre);
            }
        }
        self.g.alpha = a;
    }
    /// A new song says its name.
    pub(super) fn draw_song(&mut self) {
        let p = self.song_in.x;
        let Some(track) = self.track.clone().filter(|_| p > 0.01) else { return };
        let t = self.theme;
        self.g.clip(self.pill_box(), 30.0);
        self.grown_over(self.hung_wide(), SONG.0, p);
        self.part(p, 0, (0.0, -10.0));
        let b = self.over_bar_box(SONG.0, SONG.1);
        let art = rect(b.x + 14.0, b.y + 14.0, 50.0, 50.0);
        self.art(art, 15.0, 20.0);
        self.part(p, 1, (0.0, -10.0));
        let words = rect(art.right() + 16.0, art.y + 3.0, SONG.0 - 14.0 - 50.0 - 16.0 - 24.0, 24.0);
        self.g.text(&track.title, words, 16.0, 700, t.text, Left);
        self.g.text(&track.artist, words.moved(0.0, 21.0), 13.5, 500, t.dim, Left);
        self.whole();
        self.g.unclip();
    }
}
