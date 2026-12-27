//! The looks of the music. Each one is a small still picture, the sheet, and pieces cut out of it that are moved, stretched and shown to
//! the music. Windows does that by itself with words of a few numbers, and nothing is painted while it plays; for pictures of the shell
//! `compose` does the same here, so that both show one and the same.
//!
//! Everything lies in a strip: along it, from the pill outwards; across it, from the edge of the screen into it. The same strip serves
//! both sides of the pill and every side of the screen, mirrored and turned by whoever shows it.
use super::colour::Colour;

/// What the music looks like. `Edge` is the liquid, which is the outline itself: there is only a little picture of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Bars,
    Wave,
    Ribbon,
    Dots,
    Blocks,
    Roots,
    Glow,
    Edge,
}

/// From one piece to the next, and how wide each is: thin, normal and wide, in units.
const PITCH: [f32; 3] = [4.0, 6.0, 9.0];
const WIDE: [f32; 3] = [2.0, 3.0, 5.0];
/// The length of the 28 pieces of the normal size, which stand beside the clock.
pub const BESIDE: f32 = 28.0 * PITCH[1];

/// Premultiplied, a pixel as Windows takes it: blue in the lowest byte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    pub long: usize,
    pub deep: usize,
    pub px: Vec<u32>,
}
impl Strip {
    /// Empty, and of this size.
    pub fn sized(&mut self, long: usize, deep: usize) {
        (self.long, self.deep) = (long, deep);
        self.px.clear();
        self.px.resize(long * deep, 0);
    }
    /// The colour, this visible, over what is there.
    fn put(&mut self, u: usize, v: usize, c: Colour, a: f32) {
        if a <= 0.0 || u >= self.long || v >= self.deep {
            return;
        }
        let a = a.min(1.0) * c.a;
        self.over(u, v, [c.b * a, c.g * a, c.r * a, a].map(|x| x * 255.0));
    }
    /// What is premultiplied already, 0 to 255, over what is there.
    fn over(&mut self, u: usize, v: usize, new: [f32; 4]) {
        let p = &mut self.px[v * self.long + u];
        let keep = 1.0 - new[3] / 255.0;
        let old = p.to_le_bytes();
        *p = u32::from_le_bytes(std::array::from_fn(|i| (new[i] + old[i] as f32 * keep + 0.5).min(255.0) as u8));
    }
    /// The colour at a point between pixels, the pixels around it taken as they lie.
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        if self.px.is_empty() {
            return [0.0; 4];
        }
        let (x, y) = ((x - 0.5).clamp(0.0, (self.long - 1) as f32), (y - 0.5).clamp(0.0, (self.deep - 1) as f32));
        let (i, j) = (x as usize, y as usize);
        let (tx, ty) = (x - i as f32, y - j as f32);
        let p = |i: usize, j: usize| self.px[j.min(self.deep - 1) * self.long + i.min(self.long - 1)].to_le_bytes();
        let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1));
        std::array::from_fn(|n| {
            let top = a[n] as f32 + (b[n] as f32 - a[n] as f32) * tx;
            let low = c[n] as f32 + (d[n] as f32 - c[n] as f32) * tx;
            top + (low - top) * ty
        })
    }
}

/// Where a point of the sheet comes to lie in the strip: `[x y 1]` times this gives the place and what to divide it by. Most are
/// plain moves and stretches; a trapezoid needs the division.
pub type Map = [[f32; 3]; 3];
pub const STILL: Map = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
fn moved(x: f32, y: f32) -> Map {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [x, y, 1.0]]
}

/// One piece of the sheet as it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// What is cut out of the sheet: left, top, right and bottom, and how round the corners of the cut are.
    pub cut: [f32; 4],
    pub round: f32,
    pub map: Map,
    pub seen: f32,
}

/// What the sheet and the pieces are made for. Whatever of this changes, the sheet is painted anew. All lengths are pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Made {
    pub form: Form,
    /// Thin, normal or wide.
    pub size: usize,
    /// Pixels to a unit.
    pub scale: f32,
    /// How long the strip is, and how thick.
    pub long: usize,
    pub deep: usize,
    /// The colour next to the pill and the one at the far end.
    pub tones: (Colour, Colour),
    /// Blocks: they stand on the far side of the strip, towards the screen, and fall that way.
    pub down: bool,
    /// All of it as visible, the far end too: where it does not reach out into a bar.
    pub even: bool,
    /// Glow: half the length and half the thickness of the pill, whose middle is where the strip begins.
    pub pill: (f32, f32),
}

/// What is heard now, and what moves on its own.
pub struct Heard<'a> {
    /// How loud each band is, 0 to 1, the bass first.
    pub levels: &'a [f32],
    /// Blocks: how high the peak of each piece still is.
    pub peaks: &'a [f32],
    /// Wave: how far it has run.
    pub phase: f32,
    /// How much of the music is there: it comes and goes from the pill outwards.
    pub shown: f32,
}

/// How many pieces of this size fit into so many pixels.
pub fn count(long: f32, size: usize, scale: f32) -> usize {
    let (p, w) = (PITCH[size.min(2)] * scale, WIDE[size.min(2)] * scale);
    (((long - w) / p + 0.01).floor() + 1.0).max(0.0) as usize
}
/// The length that `n` pieces of this size take, with the air after the last.
pub fn length(n: usize, size: usize, scale: f32) -> f32 {
    n as f32 * PITCH[size.min(2)] * scale
}

/// How loud piece `k` of `n` is: the loudest of the bands it stands for, or what lies between two of them.
pub fn level(levels: &[f32], k: usize, n: usize) -> f32 {
    let all = levels.len();
    if all == 0 || n == 0 {
        return 0.0;
    }
    if n <= all {
        let (a, b) = (k * all / n, ((k + 1) * all / n).max(k * all / n + 1));
        return levels[a.min(all - 1)..b.min(all)].iter().copied().fold(0.0, f32::max);
    }
    let at = k as f32 * (all - 1) as f32 / (n - 1) as f32;
    let i = (at as usize).min(all - 2);
    levels[i] + (levels[i + 1] - levels[i]) * (at - i as f32)
}
/// The loudness at this part of the way, as one smooth line through all of them.
fn flowing(levels: &[f32], at: f32) -> f32 {
    let n = levels.len();
    if n < 2 {
        return levels.first().copied().unwrap_or(0.0);
    }
    let x = at.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (x as usize).min(n - 2);
    let t = x - i as f32;
    // Each is evened with those around it first, or the line would have a tooth at every band.
    let p = |k: isize| {
        let v = |d: isize| levels[(k + d).clamp(0, n as isize - 1) as usize];
        0.1 * (v(-2) + v(2)) + 0.25 * (v(-1) + v(1)) + 0.3 * v(0)
    };
    let i = i as isize;
    let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
    let (t2, t3) = (t * t, t * t * t);
    (0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)).clamp(0.0, 1.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How visible it is this part of the way out: it comes in from the pill, and fades towards the far end.
pub fn fade(shown: f32, far: f32) -> f32 {
    smooth(shown * 2.0 - far) * (1.0 - far * far * 0.8)
}

/// How much of the pixel around this point lies inside a box with round corners: its middle, half its sides, and its radius.
fn inside(at: (f32, f32), mid: (f32, f32), half: (f32, f32), r: f32) -> f32 {
    let r = r.min(half.0).min(half.1);
    let q = ((at.0 - mid.0).abs() - half.0 + r, (at.1 - mid.1).abs() - half.1 + r);
    let out = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt() + q.0.max(q.1).min(0.0) - r;
    (0.5 - out).clamp(0.0, 1.0)
}

/// The sizes of a look in whole pixels.
struct Sizes {
    /// From one piece to the next, and the width of each.
    p: f32,
    w: f32,
    /// How many there are.
    n: usize,
    k: f32,
    long: f32,
    deep: f32,
}
impl Made {
    fn sizes(&self) -> Sizes {
        let (k, size) = (self.scale, self.size.min(2));
        Sizes { p: PITCH[size] * k, w: (WIDE[size] * k).round().max(1.0), n: count(self.long as f32, size, k), k, long: self.long as f32, deep: self.deep as f32 }
    }
    fn tone(&self, far: f32) -> Colour {
        self.tones.0.mix(self.tones.1, far)
    }
    fn fade(&self, shown: f32, far: f32) -> f32 {
        fade(shown, if self.even { 0.0 } else { far })
    }
    /// The columns of the sheet run from the colour at the pill to that at the far end.
    fn column(&self, u: usize) -> Colour {
        self.tone((u as f32 + 0.5) / (self.long as f32).max(1.0))
    }

    /// Wave: from one stretch of the line to the next. A longer line has longer ones and not more of them, and its waves are as
    /// much longer. And the thicknesses there are, thick to thin.
    fn stretch(&self) -> f32 {
        (4.0 * self.scale).round().max((self.long as f32 / 42.0).ceil()).max(2.0)
    }
    const THICKS: usize = 6;
    fn thick(&self, j: usize) -> f32 {
        [1.7, 2.5, 3.8][self.size.min(2)] * self.scale * (1.0 - 0.6 * j as f32 / (Self::THICKS - 1) as f32)
    }
    fn row(&self) -> f32 {
        self.thick(0).ceil() + 4.0
    }
    /// Glow: how round the end of the pill is, and how far the light reaches from the middle of that round.
    fn cap(&self) -> (f32, f32) {
        let r = self.pill.1.min(self.pill.0).round();
        (r, (self.long as f32 - self.pill.0 + r).max(r + 1.0).floor())
    }

    /// The still picture the pieces are cut from.
    pub fn sheet(&self) -> Strip {
        let Sizes { p, w, n, k, deep, .. } = self.sizes();
        let mut s = Strip::default();
        let wide = self.long;
        match self.form {
            // The cut gives these their shape.
            Form::Bars | Form::Edge => {
                s.sized(wide, self.deep);
                for u in 0..s.long {
                    (0..s.deep).for_each(|v| s.put(u, v, self.column(u), 1.0));
                }
            }
            Form::Dots => {
                s.sized(wide, self.deep);
                let (d, down, rows) = self.dot();
                let rows = rows as isize;
                for i in 0..n {
                    let mid = (i as f32 * p).round() + d / 2.0;
                    for row in -rows..=rows {
                        // The outer ones are a little smaller.
                        let r = d / 2.0 * (1.0 - 0.08 * row.unsigned_abs() as f32);
                        let at = (deep / 2.0).floor() + 0.5 + row as f32 * down;
                        for v in (at - r - 1.0).max(0.0) as usize..(at + r + 1.0) as usize {
                            for u in (mid - r - 1.0).max(0.0) as usize..(mid + r + 1.0) as usize {
                                s.put(u, v, self.column(u), inside((u as f32 + 0.5, v as f32 + 0.5), (mid, at), (r, r), r));
                            }
                        }
                    }
                }
            }
            Form::Blocks => {
                let (tall, step, peak) = self.block();
                let w = self.block_wide();
                s.sized(wide, self.deep + peak as usize);
                for i in 0..n {
                    let mid = (i as f32 * p).round() + w / 2.0;
                    let one = |s: &mut Strip, top: f32, high: f32| {
                        for v in top.max(0.0) as usize..(top + high).ceil() as usize {
                            for u in (mid - w / 2.0) as usize..(mid + w / 2.0).ceil() as usize {
                                let a = inside((u as f32 + 0.5, v as f32 + 0.5), (mid, top + high / 2.0), (w / 2.0, high / 2.0), k);
                                s.put(u, v, self.column(u), a);
                            }
                        }
                    };
                    let mut top = deep - tall;
                    while top >= 0.0 {
                        one(&mut s, top, tall);
                        top -= step;
                    }
                    // Below them, the small one of the peak.
                    one(&mut s, deep, peak);
                }
            }
            Form::Roots => {
                let flare = (4.0 * k).round();
                s.sized(wide, self.deep + flare as usize);
                let (base, tip) = (w * 0.66, w * 0.34);
                for i in 0..n {
                    let mid = (i as f32 * p).round() + w / 2.0;
                    let across = |u: usize| (u as f32 + 0.5 - mid).abs();
                    let columns = (mid - base - flare).max(0.0) as usize..(mid + base + flare).ceil() as usize;
                    // A whole root, thick above and thinning to a round end.
                    let end = deep - tip - 0.5;
                    for v in 0..self.deep {
                        let y = v as f32 + 0.5;
                        let half = base + (tip - base) * (y / end).min(1.0);
                        for u in columns.clone() {
                            let out = if y <= end { across(u) - half } else { across(u).hypot(y - end) - tip };
                            s.put(u, v, self.column(u), (0.5 - out).clamp(0.0, 1.0));
                        }
                    }
                    // Where it leaves the edge it is drawn out wide, as anything liquid is.
                    for v in 0..flare as usize {
                        let near = 1.0 - (v as f32 + 0.5) / flare;
                        for u in columns.clone() {
                            s.put(u, self.deep + v, self.column(u), (base * 0.6 + flare * 0.8 * near * near - across(u) + 0.5).clamp(0.0, 1.0));
                        }
                    }
                }
            }
            Form::Wave => {
                let row = self.row();
                s.sized(wide, row as usize * Self::THICKS);
                for j in 0..Self::THICKS {
                    let (mid, half) = (j as f32 * row + row / 2.0, self.thick(j) / 2.0);
                    for v in (j as f32 * row) as usize..((j + 1) as f32 * row) as usize {
                        let a = (half - (v as f32 + 0.5 - mid).abs() + 0.5).clamp(0.0, 1.0);
                        (0..s.long).for_each(|u| s.put(u, v, self.column(u), a));
                    }
                }
            }
            Form::Ribbon => {
                s.sized(wide, self.deep);
                let (mid, full) = (deep / 2.0, deep / 2.0 - 1.5);
                for v in 0..s.deep {
                    let from = (v as f32 + 0.5 - mid).abs();
                    // Soft over three pixels, for it is mostly seen smaller than this.
                    let cover = ((full - from) / 2.5 + 0.5).clamp(0.0, 1.0);
                    // A clear edge around a soft body, a little fuller towards the middle. Both grow and shrink with it.
                    let edge = ((from / full - 0.7) / 0.1).clamp(0.0, 1.0);
                    let body = 0.55 - 0.25 * (from / full).min(1.0);
                    (0..s.long).for_each(|u| s.put(u, v, self.column(u), cover * (body + (0.95 - body) * edge)));
                }
            }
            Form::Glow => {
                let (r, reach) = self.cap();
                let columns = reach as usize;
                // The round end with what is beyond it, and beside that, apart from it, the few columns that are stretched along the
                // straight part.
                s.sized(columns + 6, self.deep);
                let soft = ((reach - r) * 0.42).max(r * 0.8);
                for v in 0..s.deep {
                    let across = (v as f32 + 0.5 - deep / 2.0).abs();
                    let dy = (across - self.pill.1 + r).max(0.0);
                    for u in (0..columns).chain(columns + 2..s.long) {
                        let x = if u < columns { u as f32 + 0.5 } else { 0.0 };
                        let out = x.hypot(dy) - r;
                        let near = (-(out.max(0.0) / soft).powi(2) * 2.0).exp();
                        // There is little room above and below: the light is drawn out to a point as it goes, and is gone before
                        // the bar ends, or it would stand there as a box.
                        let high = deep / 2.0 * (1.0 - 0.7 * smooth((x - r * 0.5) / (reach - r * 0.5)));
                        let room = smooth((high - across) / (6.0 * k));
                        // Nothing lies on the pill itself, and nothing ends in a line.
                        let ends = smooth((reach - x) / (reach - r).max(1.0) * 2.0);
                        s.put(u, v, self.tone((x / reach).min(1.0)), near * ends * room * (out + 0.5).clamp(0.0, 1.0));
                    }
                }
            }
        }
        s
    }
    /// How large a dot is, from one row to the next, and how many rows there are above the middle one.
    fn dot(&self) -> (f32, f32, f32) {
        let k = self.scale;
        let size = self.size.min(2);
        let (d, down) = (WIDE[size] * k + 0.3 * k, ([4.0, 4.0, 6.0][size] * k).round().max(2.0));
        (d, down, ((self.deep as f32 - d) / 2.0 / down).floor().max(0.0))
    }
    /// How wide a block is: wider than a bar, so that they are seen as blocks and not as dots.
    fn block_wide(&self) -> f32 {
        ((PITCH[self.size.min(2)] - 2.0) * self.scale).round().max(1.0)
    }
    /// How high a block is, from one to the next, and how high the mark of the peak is.
    fn block(&self) -> (f32, f32, f32) {
        let k = self.scale;
        ((3.0 * k).round().max(2.0), (4.0 * k).round().max(3.0), (1.5 * k).round().max(1.0))
    }

    /// The pieces as what is heard wants them. Their number depends on nothing but what the sheet is made for.
    pub fn pieces(&self, heard: &Heard, out: &mut Vec<Sprite>) {
        out.clear();
        let Sizes { p, w, n, k, long, deep } = self.sizes();
        let shown = heard.shown;
        let piece = |cut: [f32; 4], round: f32, map: Map, seen: f32| Sprite { cut, round, map, seen };
        let columns = |i: usize| {
            let x = (i as f32 * p).round();
            (x, x + w)
        };
        match self.form {
            Form::Bars => out.extend((0..n).map(|i| {
                let far = i as f32 / n as f32;
                let (l, r) = columns(i);
                // In whole pixels: at this pace nobody sees less than that.
                let h = (3.0 * k + level(heard.levels, i, n) * (deep - 3.0 * k)).round();
                piece([l, (deep - h) / 2.0, r, (deep + h) / 2.0], w / 2.0, STILL, self.fade(shown, far))
            })),
            Form::Dots => {
                let (d, down, rows) = self.dot();
                out.extend((0..n).map(|i| {
                    let far = i as f32 / n as f32;
                    let (l, _) = columns(i);
                    // The middle dot is always there; the others light up above and below it, one pair after the other.
                    let lit = (level(heard.levels, i, n) * (rows + 0.6)).floor().min(rows);
                    let reach = lit * down + d / 2.0;
                    let mid = (deep / 2.0).floor() + 0.5;
                    piece([l, (mid - reach).floor(), l + d.ceil(), (mid + reach).ceil()], 0.0, STILL, self.fade(shown, far))
                }))
            }
            Form::Blocks => {
                let (tall, step, peak) = self.block();
                let many = ((deep - tall) / step).floor() + 1.0;
                let columns = |i: usize| {
                    let x = (i as f32 * p).round();
                    (x, x + self.block_wide())
                };
                // The sheet stands on its lower side; turned over where they stand on the upper one.
                let turn = |up: f32| if self.down { moved(0.0, -up) } else { [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, deep + up, 1.0]] };
                for i in 0..n {
                    let far = i as f32 / n as f32;
                    let (l, r) = columns(i);
                    let high = (level(heard.levels, i, n) * many * step - (step - tall)).max(tall).round();
                    out.push(piece([l, deep - high, r, deep], k, turn(0.0), self.fade(shown, far)));
                }
                for i in 0..n {
                    let far = i as f32 / n as f32;
                    let (l, r) = columns(i);
                    // The peak stays a moment where the loudest was, and comes down on its own.
                    let top = heard.peaks.get(i).copied().unwrap_or(0.0);
                    let at = (top * many * step).round().max(tall);
                    let above = top > level(heard.levels, i, n) + 0.04;
                    let seen = if above { 0.9 * self.fade(shown, far) } else { 0.0 };
                    out.push(piece([l, deep, r, deep + peak], k, turn(at), seen));
                }
            }
            Form::Roots => {
                let flare = (4.0 * k).round();
                let margin = w;
                for i in 0..n {
                    let far = i as f32 / n as f32;
                    let (l, r) = columns(i);
                    let cut = [l - margin, deep, r + margin, deep + flare];
                    out.push(piece(cut, 0.0, moved(0.0, -deep), self.fade(shown, far)));
                }
                for i in 0..n {
                    let far = i as f32 / n as f32;
                    let (l, r) = columns(i);
                    // What is not seen of it has gone back into the edge.
                    let reach = (3.0 * k + level(heard.levels, i, n) * (deep - 3.0 * k)).round();
                    out.push(piece([l - 1.0, 0.0, r + 1.0, deep], 0.0, moved(0.0, reach - deep), self.fade(shown, far)));
                }
            }
            Form::Wave => {
                let (step, row) = (self.stretch(), self.row());
                let turn = std::f32::consts::TAU / (13.0 * step * [0.75, 1.0, 1.4][self.size.min(2)]);
                let mid = deep / 2.0;
                let y = |u: f32| {
                    // It leaves the pill flat.
                    let swing = (flowing(heard.levels, u / long) * 1.25).min(1.0) * smooth(u / (18.0 * k)) * (mid - self.thick(0) / 2.0 - 1.0);
                    mid + swing * (u * turn - heard.phase).sin()
                };
                let many = (long / step).ceil() as usize;
                out.extend((0..many).map(|i| {
                    let (a, b) = (i as f32 * step, ((i + 1) as f32 * step).min(long));
                    let far = (a + b) / 2.0 / long;
                    let j = (far * (Self::THICKS - 1) as f32).round() as usize;
                    let centre = j as f32 * row + row / 2.0;
                    let (from, to) = (y(a), y(b));
                    let slope = (to - from) / (b - a).max(1.0);
                    // As thick across the line where it is steep, and not down the column.
                    let tall = (1.0 + slope * slope).sqrt().min(2.0);
                    let map = [[1.0, slope, 0.0], [0.0, tall, 0.0], [0.0, from - slope * a - centre * tall, 1.0]];
                    let ends = smooth((long - b) / (10.0 * k) + 0.25);
                    piece([a, j as f32 * row, b, (j + 1) as f32 * row], 0.0, map, self.fade(shown, far) * ends)
                }))
            }
            Form::Ribbon => {
                // As many however long it is.
                let step = (6.0 * k).round().max((long / 28.0).ceil()).max(2.0);
                let (mid, full) = (deep / 2.0, deep / 2.0 - 1.5);
                let many = (long / step).ceil() as usize;
                let half = |u: f32| {
                    let ends = smooth((long - u) / (20.0 * k));
                    let least = [0.6, 1.0, 1.5][self.size.min(2)] * k;
                    least + flowing(heard.levels, u / long) * (full - least) * smooth(u / (24.0 * k) + 0.08) * ends
                };
                out.extend((0..many).map(|i| {
                    let (a, b) = (i as f32 * step, ((i + 1) as f32 * step).min(long));
                    let (from, to) = (half(a), half(b));
                    let far = (a + b) / 2.0 / long;
                    let wide = (b - a).max(1.0);
                    // A trapezoid as high at its near end as `from` says and at its far end as `to`: the rectangle seen at a slant.
                    let g = (from / to - 1.0) / wide;
                    let (grow, high) = (from / to, from / full);
                    let one = 1.0 - g * a;
                    let map = [[a * g + grow, mid * g, g], [0.0, high, 0.0], [a * (one - grow), mid * one - high * mid, one]];
                    piece([a, 0.0, b, deep], 0.0, map, self.fade(shown, far))
                }))
            }
            Form::Glow => {
                // The bass breathes: the light gets wider and brighter with it.
                let bass = (heard.levels.iter().take(4).sum::<f32>() / 4.0).clamp(0.0, 1.0);
                let (r, reach) = self.cap();
                let straight = (self.pill.0 - r).max(0.0).round();
                let seen = (0.16 + 0.6 * bass) * smooth(shown) * [0.75, 1.0, 1.0][self.size.min(2)];
                // Never longer than the strip has room for, or it would end in a line.
                let breath = (0.35 + 0.65 * bass) * [0.7, 0.85, 1.0][self.size.min(2)];
                let flat = [[straight / 2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-(reach + 3.0) * straight / 2.0, 0.0, 1.0]];
                out.push(piece([reach + 3.0, 0.0, reach + 5.0, deep], 0.0, flat, seen));
                out.push(piece([0.0, 0.0, r, deep], 0.0, moved(straight, 0.0), seen));
                let wide = [[breath, 0.0, 0.0], [0.0, 1.0, 0.0], [straight + r - r * breath, 0.0, 1.0]];
                out.push(piece([r, 0.0, reach, deep], 0.0, wide, seen));
            }
            Form::Edge => out.extend((0..self.long).map(|u| {
                let x = u as f32 + 0.5;
                // The outline with its crests, as the liquid swings it.
                let crest = flowing(heard.levels, x / long) * (0.55 - 0.45 * (x / (26.0 * k) * std::f32::consts::TAU).cos());
                let high = deep * 0.24 + crest * deep * 0.7 * smooth(x / (8.0 * k)) * smooth((long - x) / (8.0 * k));
                piece([u as f32, 0.0, u as f32 + 1.0, high], 0.0, STILL, smooth(shown))
            })),
        }
    }
}

/// The corner of the cut of a piece, moved as it is moved.
fn carried(m: &Map, x: f32, y: f32) -> (f32, f32) {
    let w = x * m[0][2] + y * m[1][2] + m[2][2];
    ((x * m[0][0] + y * m[1][0] + m[2][0]) / w, (x * m[0][1] + y * m[1][1] + m[2][1]) / w)
}
/// The way back, or none where the piece has no size.
fn back(m: &Map) -> Option<Map> {
    let c = |a: usize, b: usize, c: usize, d: usize| m[a][b] * m[c][d] - m[a][d] * m[c][b];
    let of = [[c(1, 1, 2, 2), c(0, 2, 2, 1), c(0, 1, 1, 2)], [c(1, 2, 2, 0), c(0, 0, 2, 2), c(0, 2, 1, 0)], [c(1, 0, 2, 1), c(0, 1, 2, 0), c(0, 0, 1, 1)]];
    let whole = m[0][0] * of[0][0] + m[0][1] * of[1][0] + m[0][2] * of[2][0];
    (whole.abs() > 1e-6).then(|| of.map(|row| row.map(|v| v / whole)))
}

/// The pieces as they would be seen, painted into a strip of this size.
pub fn compose(sheet: &Strip, pieces: &[Sprite], long: usize, deep: usize, out: &mut Strip) {
    out.sized(long, deep);
    for s in pieces.iter().filter(|s| s.seen > 0.004) {
        let [l, t, r, b] = s.cut;
        if r <= l || b <= t {
            continue;
        }
        let Some(way) = back(&s.map) else { continue };
        let at = [(l, t), (r, t), (l, b), (r, b)].map(|c| carried(&s.map, c.0, c.1));
        let (x0, x1) = at.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (y0, y1) = at.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        for u in x0.floor().max(0.0) as usize..(x1.ceil().max(0.0) as usize).min(long) {
            // Upright lines stay upright in every map, so a column of the strip comes from one column of the sheet. Its edges are
            // softened as they are seen, however much the piece is stretched.
            let x = carried(&way, u as f32 + 0.5, 0.0).0;
            let (top, low) = (carried(&s.map, x, t).1, carried(&s.map, x, b).1);
            let (mid, half) = (((x0 + x1) / 2.0, (top + low) / 2.0), ((x1 - x0) / 2.0, (low - top).abs() / 2.0));
            for v in y0.floor().max(0.0) as usize..(y1.ceil().max(0.0) as usize).min(deep) {
                let cover = inside((u as f32 + 0.5, v as f32 + 0.5), mid, half, s.round) * s.seen.min(1.0);
                if cover > 0.0 {
                    let from = carried(&way, u as f32 + 0.5, v as f32 + 0.5);
                    let c = sheet.at(from.0, from.1);
                    out.over(u, v, c.map(|x| x * cover));
                }
            }
        }
    }
}

/// How long a peak of the blocks is held, and how fast it comes down then, in heights a second.
const HELD: f32 = 0.35;
const FALL: f32 = 0.9;

/// The peaks of the blocks, which go on falling after the sound has stopped.
#[derive(Clone, Debug, Default)]
pub struct Peaks {
    pub high: Vec<f32>,
    /// For so long each still stays where it is.
    held: Vec<f32>,
}
impl Peaks {
    /// `dt` seconds on. Says whether any of them is still above what is heard.
    pub fn step(&mut self, levels: &[f32], n: usize, dt: f32) -> bool {
        self.high.resize(n, 0.0);
        self.held.resize(n, 0.0);
        let mut up = false;
        for i in 0..n {
            let now = level(levels, i, n);
            if now >= self.high[i] {
                (self.high[i], self.held[i]) = (now, HELD);
            } else if self.held[i] > 0.0 {
                self.held[i] -= dt;
            } else {
                self.high[i] = (self.high[i] - FALL * dt).max(now);
            }
            up |= self.high[i] > now + 0.001;
        }
        up
    }
}

/// How a strip lies on the screen: from where it begins, so far in pixels for one step along it, and so far for one across.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lie {
    pub at: (f32, f32),
    pub along: (f32, f32),
    pub across: (f32, f32),
}
impl Lie {
    pub fn point(&self, u: f32, v: f32) -> (f32, f32) {
        (self.at.0 + u * self.along.0 + v * self.across.0, self.at.1 + u * self.along.1 + v * self.across.1)
    }
}

/// The strip as it stands on the screen: where its upper left corner is, its size, and the pixels in rows.
pub fn turned(s: &Strip, lie: &Lie) -> ((f32, f32), usize, usize, Vec<u32>) {
    let (a, b) = (lie.point(0.0, 0.0), lie.point(s.long as f32, s.deep as f32));
    let at = (a.0.min(b.0), a.1.min(b.1));
    let (w, h) = ((a.0 - b.0).abs() as usize, (a.1 - b.1).abs() as usize);
    let mut out = vec![0; w * h];
    for v in 0..s.deep {
        for u in 0..s.long {
            let (x, y) = lie.point(u as f32 + 0.5, v as f32 + 0.5);
            let (x, y) = ((x - at.0) as usize, (y - at.1) as usize);
            if x < w && y < h {
                out[y * w + x] = s.px[v * s.long + u];
            }
        }
    }
    (at, w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: Colour = Colour { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    const ALL: [Form; 8] = [Form::Bars, Form::Wave, Form::Ribbon, Form::Dots, Form::Blocks, Form::Roots, Form::Glow, Form::Edge];

    fn made(form: Form, size: usize) -> Made {
        let deep = if form == Form::Glow { 44 } else { 28 };
        Made { form, size, scale: 1.0, long: 168, deep, tones: (RED, RED), down: true, even: false, pill: (80.0, 16.0) }
    }
    fn drawn(m: &Made, level: f32, shown: f32) -> Strip {
        let levels = [level; 28];
        let mut pieces = vec![];
        m.pieces(&Heard { levels: &levels, peaks: &[], phase: 0.3, shown }, &mut pieces);
        let mut out = Strip::default();
        compose(&m.sheet(), &pieces, m.long, m.deep, &mut out);
        out
    }
    fn lit(s: &Strip) -> u32 {
        s.px.iter().map(|p| p >> 24).sum()
    }

    #[test]
    fn as_many_as_there_were_stand_beside_the_clock() {
        assert_eq!(count(BESIDE, 1, 1.0), 28);
        assert_eq!(count(BESIDE, 0, 1.0), 42);
        assert_eq!(count(BESIDE, 2, 1.0), 19);
        assert_eq!(count(BESIDE * 1.5, 1, 1.5), 28);
        assert_eq!(count(1.0, 1, 1.0), 0);
    }
    #[test]
    fn every_band_is_heard_however_many_stand() {
        let mut levels = [0.0; 28];
        for hot in 0..28 {
            levels = [0.0; 28];
            levels[hot] = 1.0;
            for n in [19, 28] {
                assert!((0..n).any(|k| level(&levels, k, n) == 1.0), "{hot} of {n}");
            }
            for n in [42, 100] {
                assert!((0..n).map(|k| level(&levels, k, n)).fold(0.0, f32::max) > 0.5, "{hot} of {n}");
            }
        }
        assert_eq!(level(&levels, 27, 28), 1.0);
        assert_eq!(level(&[], 0, 3), 0.0);
    }
    #[test]
    fn a_louder_song_shows_more_of_every_look() {
        for form in ALL {
            for size in 0..3 {
                let m = made(form, size);
                let (quiet, loud) = (drawn(&m, 0.0, 1.0), drawn(&m, 1.0, 1.0));
                // The wave is one line however loud: it is where it goes that changes.
                if form == Form::Wave {
                    assert!(quiet.px != loud.px && lit(&quiet) > 0, "{size}");
                } else {
                    assert!(lit(&loud) > lit(&quiet), "{form:?} {size} {} {}", lit(&loud), lit(&quiet));
                }
                // Premultiplied: no colour is brighter than its pixel is solid.
                assert!(loud.px.iter().all(|p| (p >> 16 & 255) <= p >> 24), "{form:?}");
                assert_eq!(lit(&drawn(&m, 1.0, 0.0)), 0, "{form:?}");
                // Too small to hold anything is no reason to fail.
                drawn(&Made { long: 3, deep: 1, ..m }, 1.0, 1.0);
                drawn(&Made { long: 0, deep: 0, ..m }, 1.0, 1.0);
            }
        }
    }
    #[test]
    fn a_line_across_the_whole_bar_takes_no_more_pieces() {
        for form in [Form::Wave, Form::Ribbon, Form::Glow] {
            let n = |long: usize| {
                let mut out = vec![];
                Made { long, ..made(form, 1) }.pieces(&Heard { levels: &[1.0; 28], peaks: &[], phase: 1.0, shown: 1.0 }, &mut out);
                out.len()
            };
            for long in [200, 700, 1500, 2500] {
                assert!(n(long) <= n(168), "{form:?} {long}");
            }
        }
    }
    #[test]
    fn how_many_pieces_there_are_does_not_hang_on_the_music() {
        for form in ALL {
            let m = made(form, 1);
            let n = |level: f32| {
                let mut out = vec![];
                m.pieces(&Heard { levels: &[level; 28], peaks: &[1.0; 28], phase: 1.0, shown: 0.5 }, &mut out);
                out.len()
            };
            assert!(n(0.0) == n(1.0) && n(0.0) > 0, "{form:?}");
        }
    }
    #[test]
    fn a_trapezoid_is_as_high_at_each_end_as_said() {
        let m = made(Form::Ribbon, 1);
        let mut levels = [0.0; 28];
        levels[10..18].fill(1.0);
        let mut pieces = vec![];
        m.pieces(&Heard { levels: &levels, peaks: &[], phase: 0.0, shown: 1.0 }, &mut pieces);
        for (i, s) in pieces.iter().enumerate() {
            let [l, t, r, b] = s.cut;
            let (near, far) = (carried(&s.map, l, t), carried(&s.map, r, t));
            assert!((near.0 - l).abs() < 0.01 && (far.0 - r).abs() < 0.01, "{i}");
            let (low, lower) = (carried(&s.map, l, b), carried(&s.map, r, b));
            // Mirrored about the middle.
            assert!((near.1 + low.1 - 28.0).abs() < 0.01 && (far.1 + lower.1 - 28.0).abs() < 0.01, "{i}");
            // And the next begins where this one ends.
            if let Some(n) = pieces.get(i + 1) {
                assert!((carried(&n.map, n.cut[0], 0.0).1 - far.1).abs() < 0.01, "{i}");
            }
            let w = back(&s.map).unwrap();
            let there = carried(&s.map, l + 1.0, 5.0);
            let again = carried(&w, there.0, there.1);
            assert!((again.0 - l - 1.0).abs() < 0.01 && (again.1 - 5.0).abs() < 0.01, "{i} {again:?}");
        }
    }
    #[test]
    fn the_glow_leaves_the_pill_alone() {
        let m = Made { long: 160, ..made(Form::Glow, 1) };
        let s = drawn(&m, 1.0, 1.0);
        let at = |u: usize, v: usize| s.px[v * s.long + u] >> 24;
        assert_eq!((at(0, 22), at(70, 22), at(20, 12)), (0, 0, 0));
        assert!(at(84, 22) > 60 && at(20, 2) > 0 && at(84, 22) > at(130, 22), "{} {} {}", at(84, 22), at(20, 2), at(130, 22));
        assert_eq!(at(159, 22), 0);
    }
    #[test]
    fn peaks_stay_a_moment_and_come_down() {
        let mut p = Peaks::default();
        assert!(!p.step(&[1.0; 28], 28, 0.016));
        let mut up = p.step(&[0.0; 28], 28, 0.2);
        assert!(up && p.high[0] == 1.0, "held");
        let mut after = 0.0;
        while up {
            up = p.step(&[0.0; 28], 28, 0.016);
            after += 0.016;
            assert!(after < 3.0);
        }
        assert!(after > 1.0 && p.high.iter().all(|h| *h < 0.02), "{after}");
    }
    #[test]
    fn a_strip_turns_to_every_side() {
        let mut s = Strip::default();
        s.sized(3, 2);
        s.px.copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        let lie = |at, along, across| Lie { at, along, across };
        // As it is.
        assert_eq!(turned(&s, &lie((10.0, 20.0), (1.0, 0.0), (0.0, 1.0))), ((10.0, 20.0), 3, 2, vec![1, 2, 3, 4, 5, 6]));
        // Before the pill it runs to the left.
        assert_eq!(turned(&s, &lie((10.0, 20.0), (-1.0, 0.0), (0.0, 1.0))), ((7.0, 20.0), 3, 2, vec![3, 2, 1, 6, 5, 4]));
        // At the right side of the screen, below the pill: down, and leftwards into the screen.
        assert_eq!(turned(&s, &lie((10.0, 20.0), (0.0, 1.0), (-1.0, 0.0))), ((8.0, 20.0), 2, 3, vec![4, 1, 5, 2, 6, 3]));
    }
}
