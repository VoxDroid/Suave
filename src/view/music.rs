//! The music beside the pill: where it may stand, and what stands there. `Stage` is all a shape of the bar has to say about itself;
//! another shape hands over another one. The pictures are drawn by `base/music.rs`; Windows shows them by itself, and where it cannot,
//! or for pictures of the shell, they are painted like everything else.
use super::*;
use crate::base::colour::dominant;
use crate::base::music::{compose, count, length, sinking, turned, Calm, Form, Heard, Lie, Made, Peaks, Sprite, Strip, BESIDE, LEAST};
use crate::ear::BANDS;
use crate::prefs::{Music, MusicColour};
use crate::settings::Opt;
use crate::theme::{hue, Theme};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// How much light reaches beyond the pill: beside the clock, and along the whole bar.
const GLOW: [f32; 2] = [190.0, 900.0];
/// From one card of the looks to the next, and how high each is.
pub(super) const CARD: (f32, f32) = (66.0, 60.0);
/// The places where painted pictures are kept: the two sides of the bar, the panel of the song, and two for each card.
const HOME: usize = 2;
const CARDS: usize = 3;

/// Where the music may stand, in the words of a side: along it, and out from it.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub side: Side,
    /// Where the pill has its middle.
    pub middle: f32,
    /// Half the length and half the thickness of the pill.
    pub pill: (f32, f32),
    /// From the middle to where the music may begin, on both sides.
    pub clear: f32,
    /// The free part of the bar, from where to where.
    pub room: (f32, f32),
    /// Across the bar: how far out from the edge of the screen it begins, and how thick it is.
    pub bar: (f32, f32),
}

#[derive(Default)]
pub struct Tune {
    /// The pieces of the look as they are now, and the two sides of it when they are painted.
    pieces: Vec<Sprite>,
    painted: [Strip; 2],
    /// How far the wave has run, and when it was moved on.
    phase: f32,
    drift: f32,
    /// How loud each band is for what flows: it swells quickly and sinks slowly, and never jumps.
    calm: Calm,
    moved: Option<Instant>,
    peaks: Peaks,
    home: Peaks,
    /// Peaks of the blocks are still coming down, so there is more to show though nothing is heard.
    pub falling: bool,
    /// The hue of the picture of the song, worked out once for each.
    song: Option<(usize, Option<f32>)>,
    /// Pictures of strips that have been painted, by where they are used, each with what it was made from. And the sheets they are
    /// cut from.
    laid: HashMap<usize, (Strip, Lie, ID2D1Bitmap1, Rect)>,
    sheets: HashMap<usize, (Made, Strip)>,
    /// What the little pictures of the settings show, and since when.
    little: Option<(Instant, [f32; BANDS], f32)>,
}
impl Tune {
    /// The song has another picture: its colour is to be found again.
    pub fn new_cover(&mut self) {
        self.song = None;
    }
    /// Nothing will move for a while: what was only kept to be quick goes.
    pub fn rest(&mut self) {
        self.laid = HashMap::new();
        self.sheets = HashMap::new();
    }
}

/// Where the peaks stand in the little pictures: just above what is heard.
fn form_peaks(form: Form, levels: &[f32], long: f32, k: f32) -> Vec<f32> {
    let more = if form == Form::Blocks { 0.25 } else { 0.0 };
    let n = sinking(form, long, 1, k).map_or(0, |s| s.0);
    (0..n).map(|i| (crate::base::music::level(levels, i, n) + more).min(1.0)).collect()
}

/// The sheet for this, painted anew only when it is another one.
fn sheet_of<'a>(sheets: &'a mut HashMap<usize, (Made, Strip)>, slot: usize, made: &Made) -> &'a Strip {
    if sheets.get(&slot).is_none_or(|s| s.0 != *made) {
        sheets.insert(slot, (*made, made.sheet()));
    }
    &sheets[&slot].1
}

/// Paint a strip where it lies.
fn lay(g: &mut crate::gfx::Gfx, tune: &mut Tune, slot: usize, strip: &Strip, lie: &Lie) {
    if !tune.laid.get(&slot).is_some_and(|l| l.0 == *strip && l.1 == *lie) {
        tune.laid.remove(&slot);
        let (at, w, h, px) = turned(strip, lie);
        let bgra = px.iter().flat_map(|p| p.to_le_bytes()).collect();
        let Some(b) = g.bitmap(&crate::os::picture::Picture { w: w as u32, h: h as u32, bgra }) else { return };
        let k = g.scale;
        tune.laid.insert(slot, (strip.clone(), *lie, b, rect(at.0 / k, at.1 / k, w as f32 / k, h as f32 / k)));
    }
    if let Some(l) = tune.laid.get(&slot) {
        g.image(&l.2, l.3);
    }
}

impl Shell {
    /// Where the music stands beside the bar as it is now.
    pub fn music_stage(&self) -> Stage {
        Stage {
            side: self.bar_at,
            middle: self.bar_at.length(self.screen()) / 2.0,
            pill: (self.island_w / 2.0, self.lit(34.0) / 2.0),
            clear: self.pill_half() + 10.0,
            room: self.sea,
            // A bar that floats, and a piece of one, begins a little away from the edge.
            bar: (self.lift(), self.prefs.bar_height),
        }
    }
    /// How much of the music is seen: it makes way for whatever comes out of the pill.
    fn tuned(&self) -> f32 {
        let out = self.home_in.x.max(self.sheet.coming.x).max(self.ending.coming.x).max(self.song_in.x).max(self.switch_in.x);
        // It goes with the piece it stands on.
        self.music_in.x * (1.0 - out * 2.0).max(0.0) * self.middle_there()
    }
    /// What the look is made for at this stage, and how each side of it lies with how much room it has. `up`: how far the bar is
    /// from its place, towards its side: nothing or less.
    fn places(&mut self, form: Form, st: &Stage, up: f32) -> (Made, [(Lie, usize, usize); 2]) {
        let k = self.g.scale;
        let size = self.prefs.music_size.at();
        let whole = self.prefs.reaches();
        let (out, deep) = match form {
            // These lie on an edge of the bar itself.
            Form::Aurora | Form::Tide => st.bar,
            Form::Silk | Form::Beads => {
                let full = (st.bar.1 - 6.0).min(36.0);
                (st.bar.0 + (st.bar.1 - full) / 2.0, full)
            }
            _ => {
                let full = (st.bar.1 - 12.0).min(28.0);
                (st.bar.0 + (st.bar.1 - full) / 2.0, full)
            }
        };
        let deep = (deep * k).round() as usize;
        let screen = self.screen();
        let (dx, dy) = st.side.inward();
        // What is one line or one light is as long on both sides; pieces stop where their side has no more room.
        let one = matches!(form, Form::Silk | Form::Tide | Form::Aurora);
        let free = [-1.0, 1.0].map(|way: f32| {
            let from = st.middle + way * if form == Form::Aurora { 0.0 } else { st.clear };
            (from, ((if way < 0.0 { from - st.room.0 } else { st.room.1 - from }) + 2.0).max(0.0) * k)
        });
        let least = free[0].1.min(free[1].1);
        let fit = |free: f32| match form {
            Form::Aurora => ((st.pill.0 + GLOW[whole as usize]) * k).min(free.max(st.pill.0 * k)).floor(),
            Form::Beads => crate::base::music::beads(free.min(BESIDE * k), size, k).1.floor(),
            Form::Silk | Form::Tide | Form::Edge => if whole { free } else { free.min(BESIDE * k) }.floor(),
            // Whole pieces only, and as many as there is room for.
            _ => length(count(free, size, k).min(count(BESIDE * k, size, k)), size, k).floor(),
        } as usize;
        let shows = free.map(|f| match if one { least } else { f.1 } {
            free if free < LEAST * k && form != Form::Aurora => 0,
            free => fit(free),
        });
        let long = match form {
            // The far end fades by the room there is beside the clock, filled or not.
            Form::Bars | Form::Beads | Form::Dots | Form::Blocks => (BESIDE * k).round() as usize,
            _ => shows[0].max(shows[1]),
        };
        let sides = [0, 1].map(|i| {
            let way = [-1.0, 1.0][i];
            let (ax, ay) = st.side.point(screen, free[i].0, out);
            let along = if st.side.upright() { (0.0, way) } else { (way, 0.0) };
            let at = (((ax + dx * up) * k).round(), ((ay + dy * up) * k).round());
            (Lie { at, along, across: (dx, dy) }, shows[i].min(long), deep)
        });
        let tones = self.tones_of(form);
        let made = Made {
            form,
            size,
            scale: k,
            long,
            deep,
            tones,
            // They fall towards the lower end of the screen, and beside an upright bar towards its side.
            down: st.side == Side::Top,
            even: false,
            pill: ((st.pill.0 * k).round(), (st.pill.1 * k).round()),
        };
        (made, sides)
    }
    /// How loud each band is, as lively as was chosen.
    fn loudness(&self) -> [f32; BANDS] {
        std::array::from_fn(|k| (self.levels[k].x * self.prefs.lively).clamp(0.0, 1.0))
    }
    /// The two colours a look is made with.
    fn tones_of(&mut self, form: Form) -> (Colour, Colour) {
        let mut tones = self.tones();
        // In one colour the veils and the lights would melt into one: they are neighbours of it.
        if matches!(form, Form::Silk | Form::Aurora) && self.prefs.music_colour != MusicColour::Fading {
            // Orange goes on to rose and not to a yellow that looks like mud, and all else away from green.
            let h = hue(tones.0);
            let by = if h < 100.0 { -52.0 } else { 48.0 };
            tones = (tones.0, Theme::new(self.dark, h + by, self.colouring().1).accent);
        }
        // Light wants a colour of its own: on a light bar the accent is dark and would be a stain, on a dark one it is pale.
        if form == Form::Aurora {
            let light = if self.dark { 0.76 } else { 0.68 };
            let bright = |c: Colour| crate::theme::oklch(light, 0.17 * self.colouring().1.min(1.0), hue(c));
            tones = (bright(tones.0), bright(tones.1));
        }
        // Two that nobody can tell apart are one, or its picture would be painted anew for each step of a colour on its way.
        let even = |v: f32| (v * 85.0).round() / 85.0;
        let even = |c: Colour| Colour { r: even(c.r), g: even(c.g), b: even(c.b), a: c.a };
        (even(tones.0), even(tones.1))
    }
    /// The colour next to the pill and the one at the far end.
    fn tones(&mut self) -> (Colour, Colour) {
        let a = self.theme.accent;
        let (h, s) = self.colouring();
        match self.prefs.music_colour {
            MusicColour::Accent => (a, a),
            MusicColour::Fading => (a, Theme::new(self.dark, h + 90.0, s.max(0.6)).accent),
            MusicColour::Song => {
                let cover = self.track.as_ref().and_then(|t| t.cover.as_ref());
                let key = cover.map_or(0, |c| std::sync::Arc::as_ptr(c) as usize);
                if self.tune.song.is_none_or(|s| s.0 != key) {
                    self.tune.song = Some((key, cover.and_then(|c| dominant(&c.bgra)).map(hue)));
                }
                // As light as the accent, so that it is seen on the bar like that; a grey picture leaves the accent.
                let c = self.tune.song.and_then(|s| s.1).map_or(a, |h| Theme::new(self.dark, h, self.prefs.vivid).accent);
                (c, c)
            }
        }
    }
    /// Time has passed for what moves on its own: the wave runs while something is heard.
    fn moved_on(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self.tune.moved.replace(now).map_or(0.0, |t| (now - t).as_secs_f32().min(0.05));
        let loud = self.levels.iter().map(|l| l.x).sum::<f32>() / BANDS as f32;
        if !self.still && loud > 0.005 {
            self.tune.phase = (self.tune.phase + dt * (0.7 + 3.4 * loud)) % TAU;
            self.tune.drift = (self.tune.drift + dt * (0.45 + 0.9 * loud)) % TAU;
        }
        let now = self.loudness();
        self.tune.calm.step(&now, dt);
        dt
    }
    /// How loud each band is for this look.
    fn heard_as(&self, form: Form) -> [f32; BANDS] {
        if matches!(form, Form::Silk | Form::Aurora | Form::Beads | Form::Tide) {
            self.tune.calm.now
        } else {
            self.loudness()
        }
    }
    /// The pieces as they are now.
    fn cut_pieces(&mut self, made: &Made, shown: f32) {
        let dt = self.moved_on();
        let levels = self.heard_as(made.form);
        let sinks = sinking(made.form, made.long as f32, made.size, made.scale);
        self.tune.falling = sinks.is_some_and(|(n, how)| self.tune.peaks.step(&levels, n, dt, how));
        // What flows is still on its way when the sound has stopped.
        let now = self.loudness();
        self.tune.falling |= levels.iter().zip(now).any(|(c, l)| (c - l).abs() > 0.004);
        let heard = Heard { levels: &levels, peaks: &self.tune.peaks.high, phase: self.tune.phase, drift: self.tune.drift, shown };
        made.pieces(&heard, &mut self.tune.pieces);
    }
    /// Let Windows show the music as it is now. `up`: how far the whole bar is from its place. Costs next to nothing, and nothing
    /// at all while what is to be seen has not changed.
    pub fn sway(&mut self, up: f32) {
        let form = self.prefs.music.form();
        let shown = if form.is_some() { self.tuned() } else { 0.0 };
        let veil = self.veil.0;
        let form = form.filter(|_| shown > 0.0 && veil > 0.0);
        if form.is_none() {
            // Out of sight the peaks are not kept for later.
            (self.tune.falling, self.tune.peaks) = (false, Peaks::default());
            if !self.g.back.lit() {
                return;
            }
        }
        let placed = form.map(|form| {
            let stage = self.music_stage();
            let (made, sides) = self.places(form, &stage, up);
            self.cut_pieces(&made, shown);
            (made, sides)
        });
        // Where it cannot be made, the next picture paints it.
        let Some(canvas) = self.g.back.music() else { return self.touch() };
        match placed {
            Some((made, sides)) => {
                let _ = canvas.sheet(&made).and_then(|_| canvas.show(&self.tune.pieces, sides, veil));
            }
            None => _ = canvas.hide(),
        }
        let _ = canvas.send();
    }
    /// The same, painted.
    pub(super) fn music(&mut self) {
        let shown = self.tuned();
        let Some(form) = self.prefs.music.form().filter(|_| shown > 0.0) else { return };
        let stage = self.music_stage();
        let (made, sides) = self.places(form, &stage, 0.0);
        self.cut_pieces(&made, shown);
        let sheet = sheet_of(&mut self.tune.sheets, 0, &made);
        for (i, (_, long, deep)) in sides.into_iter().enumerate() {
            compose(sheet, &self.tune.pieces, long, deep, &mut self.tune.painted[i]);
        }
        for (i, (lie, ..)) in sides.into_iter().enumerate() {
            let strip = std::mem::take(&mut self.tune.painted[i]);
            lay(&mut self.g, &mut self.tune, i, &strip, &lie);
            self.tune.painted[i] = strip;
        }
    }
    /// The boxes in which the painted music moves, if it is there at all.
    pub(super) fn music_strips(&mut self) -> Vec<Rect> {
        let Some(form) = self.prefs.music.form().filter(|_| !self.beams() && self.music_in.x >= 0.01 && self.stands(1)) else { return vec![] };
        let k = self.g.scale;
        let stage = self.music_stage();
        let boxes = self.places(form, &stage, 0.0).1.map(|(lie, long, deep)| {
            let (a, b) = (lie.point(0.0, 0.0), lie.point(long as f32, deep as f32));
            rect(a.0.min(b.0) / k, a.1.min(b.1) / k, (a.0 - b.0).abs() / k, (a.1 - b.1).abs() / k)
        });
        // The light lies around the pill, so the two halves and what is between them are one.
        if form == Form::Aurora {
            let [a, b] = boxes;
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            return vec![rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)];
        }
        boxes.into_iter().filter(|b| b.w > 0.0 && b.h > 0.0).collect()
    }

    /// The panel of the song shows the look too, in a box of its own, from the bass at the left to the treble. False where the plain
    /// bars say it best.
    pub(super) fn song_music(&mut self, r: Rect) -> bool {
        let Some(form) = self.prefs.music.form().filter(|f| !matches!(f, Form::Bars | Form::Aurora)) else { return false };
        let dt = self.moved_on();
        let k = self.g.scale;
        let size = self.prefs.music_size.at();
        let levels = self.heard_as(form);
        let tones = self.tones_of(form);
        // Quiet in colour until it plays.
        let tones = (self.theme.higher.mix(tones.0, self.music_in.x), self.theme.higher.mix(tones.1, self.music_in.x));
        let (long, deep) = ((r.w * k).round() as usize, (r.h * k).round() as usize);
        if let Some((n, how)) = sinking(form, long as f32, size, k) {
            self.tune.home.step(&levels, n, dt, how);
        }
        let made = Made { form, size, scale: k, long, deep, tones, down: true, even: true, pill: (0.0, 0.0) };
        let mut pieces = vec![];
        made.pieces(&Heard { levels: &levels, peaks: &self.tune.home.high, phase: self.tune.phase, drift: self.tune.drift, shown: 1.0 }, &mut pieces);
        let mut strip = Strip::default();
        compose(sheet_of(&mut self.tune.sheets, HOME, &made), &pieces, long, deep, &mut strip);
        let (at, across) = ((r.x, r.y), 1.0);
        let lie = Lie { at: ((at.0 * k).round(), (at.1 * k).round()), along: (1.0, 0.0), across: (0.0, across) };
        lay(&mut self.g, &mut self.tune, HOME, &strip, &lie);
        true
    }
    /// What Windows was given is the chosen look and nothing of another one; with none to show, nothing of it is to be seen.
    #[cfg(feature = "tour")]
    pub fn music_is_shown(&mut self) -> bool {
        let (form, pieces) = (self.prefs.music.form(), self.tune.pieces.len());
        let Some((seen, all, of)) = self.g.back.music().map(|c| c.seen()) else { return false };
        match form {
            Some(form) => of == Some(form) && all == 2 * pieces && seen > 0,
            None => seen == 0,
        }
    }
    /// Does Windows show nothing of the music?
    #[cfg(feature = "tour")]
    pub fn music_is_away(&mut self) -> bool {
        self.g.back.music().is_some_and(|c| c.seen().0 == 0)
    }
    /// Are the little pictures of the looks on the screen? They move while music plays.
    pub(crate) fn looks_shown(&self) -> bool {
        self.open == Some(Panel::Quick) && self.page == Page::Bar
    }
    /// The looks, each a card with a little picture of it, three in a row.
    pub(super) fn music_looks(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let wide = (w - 8.0 * 2.0) / 3.0;
        if self.listening {
            self.moved_on();
        }
        for n in 0..Music::ALL.len() {
            let r = rect(x + (n % 3) as f32 * (wide + 8.0), y + (n / 3) as f32 * CARD.0, wide, CARD.1);
            let id = Id::Set(Opt::Music, n);
            let (hot, down) = self.feel(&id);
            let on = self.anim(&id, 2, (self.prefs.music.at() == n) as u8 as f32, false);
            let r = r.inset(down * 1.5, down * 1.5);
            self.g.fill(r, 18.0, t.raised.mix(t.higher, hot).mix(t.held, on));
            self.miniature(n, rect(r.x + 8.0, r.y + 7.0, r.w - 16.0, 28.0), t.accent.mix(t.on_held, on));
            self.g.text(Music::WORDS[n], rect(r.x, r.bottom() - 22.0, r.w, 18.0), 12.5, 600, t.text.mix(t.on_held, on), Centre);
            self.spot(&id, r);
        }
        y + Music::ALL.len().div_ceil(3) as f32 * CARD.0
    }
    /// A bar in small: the pill in the middle, and the look beside it. What is heard moves it; else it holds still.
    fn miniature(&mut self, n: usize, r: Rect, ink: Colour) {
        let t = self.theme;
        let look = Music::nth(n);
        let k = self.g.scale;
        let form = look.form().or((look == Music::Liquid).then_some(Form::Edge));
        let glow = form == Some(Form::Aurora);
        let pill = (8.0, 3.0);
        let middle = (r.cx() * k).round() / k;
        let body = rect(middle - pill.0, r.cy() - pill.1, pill.0 * 2.0, pill.1 * 2.0);
        let Some(form) = form else {
            // Off: the pill alone, and a quiet line.
            self.g.fill(rect(r.x + 14.0, r.cy() - 0.75, r.w - 28.0, 1.5), 0.75, t.dim.faint(0.45));
            return self.g.fill(body, pill.1, t.dim);
        };
        let (levels, phase) = if self.listening {
            // Thirty times a second is as good as sixty for pictures this small, and half the work.
            if self.tune.little.is_none_or(|l| l.0.elapsed().as_millis() >= 30) {
                self.tune.little = Some((Instant::now(), self.tune.calm.now, self.tune.phase));
            }
            self.tune.little.map_or(([0.0; BANDS], 0.0), |l| (l.1, l.2))
        } else {
            (std::array::from_fn(|i| (0.52 + 0.3 * (i as f32 * 0.55).sin() + 0.16 * (i as f32 * 1.7).sin()) * (1.0 - i as f32 / 60.0)), 0.0)
        };
        let room = (r.w / 2.0 - pill.0 - 5.0) * k;
        let peaks: Vec<f32> = form_peaks(form, &levels, room, k);
        // The colour chosen for the music, except on the card that is on, which has its own.
        let tones = self.tones_of(form);
        let tones = if !matches!(form, Form::Silk | Form::Aurora) && self.prefs.music.at() == n && self.prefs.music_colour == MusicColour::Accent { (ink, ink) } else { tones };
        let from = if glow { 0.0 } else { pill.0 + 5.0 };
        let long = ((r.w / 2.0 - from) * k).floor() as usize;
        let deep = (r.h * k).round() as usize;
        let made = Made { form, size: 1, scale: k, long, deep, tones, down: true, even: true, pill: (pill.0 * k, pill.1 * k) };
        let mut pieces = vec![];
        made.pieces(&Heard { levels: &levels, peaks: &peaks, phase, drift: self.tune.drift, shown: 1.0 }, &mut pieces);
        let mut strip = Strip::default();
        compose(sheet_of(&mut self.tune.sheets, CARDS + n * 2, &made), &pieces, long, deep, &mut strip);
        for (side, way) in [-1.0, 1.0].into_iter().enumerate() {
            let lie = Lie { at: (((middle + way * from) * k).round(), (r.y * k).round()), along: (way, 0.0), across: (0.0, 1.0) };
            lay(&mut self.g, &mut self.tune, CARDS + n * 2 + side, &strip, &lie);
        }
        self.g.fill(body, pill.1, if glow { t.text } else { t.dim });
    }
}
