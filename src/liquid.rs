//! The one shape everything lives in: the opening of the screen, with whatever grows out of its edges.
//! It is a plain polygon whose corners are softened, inward and outward alike, by no more than their
//! sides allow. That is why a bulge can start from nothing without a seam.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}
pub fn at(x: f32, y: f32, r: f32) -> Corner {
    Corner { x, y, r }
}

/// A straight line to `from`, then a curve by way of `c1` and `c2` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub from: (f32, f32),
    pub c1: (f32, f32),
    pub c2: (f32, f32),
    pub to: (f32, f32),
}

/// The curve starts earlier than a circle would and bends more gently at its ends.
const REACH: f32 = 1.28;
const PULL: f32 = 0.32;

pub fn soften(p: &[Corner]) -> Vec<Bend> {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, c, b) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (la, lb) = ((a.x - c.x).hypot(a.y - c.y), (b.x - c.x).hypot(b.y - c.y));
            let r = (c.r * REACH).min(la / 2.0).min(lb / 2.0);
            let toward = |o: Corner, l: f32, m: f32| if l < 0.01 { (c.x, c.y) } else { (c.x + (o.x - c.x) / l * m, c.y + (o.y - c.y) / l * m) };
            Bend { from: toward(a, la, r), c1: toward(a, la, r * PULL), c2: toward(b, lb, r * PULL), to: toward(b, lb, r) }
        })
        .collect()
}

/// What grows out of the frame right now. All lengths may be zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
    /// The height of the bar and the width of the other three sides.
    pub bar: f32,
    pub side: f32,
    /// Width and depth.
    pub pill: (f32, f32),
    pub quick: (f32, f32),
    pub dock: (f32, f32),
    /// What swells out of the top of the dock: its left and right edge, and how far it stands above the dock.
    pub bud: (f32, f32, f32),
    /// Depth and height of what comes out on the right.
    pub level: (f32, f32),
    /// How deep the lower edge of the bar swings, from the pill outwards on both sides.
    pub waves: [f32; WAVES],
    /// How round the corners are; 1 as it was made, which is also what nothing means.
    pub round: f32,
}

pub const WAVES: usize = 7;
/// From one crest to the next, and from the pill to the first.
const STEP: f32 = 52.0;
const CLEAR: f32 = 22.0;

const LEAST: f32 = 0.05;

/// How far the two ends of a side lean apart. A side that is only a few pixels long has no room for round corners; it
/// starts as a long gentle slope and stands up as it grows.
fn lean(d: f32) -> f32 {
    let k = (1.0 - d / 84.0).max(0.0);
    30.0 * k * k
}

pub fn outline(s: &Shape) -> Vec<Corner> {
    let (l, t, r, b, c) = (s.side, s.bar, s.w - s.side, s.h - s.side, s.w / 2.0);
    let mut p = vec![at(l, t, 26.0)];
    let (w, d) = (s.pill.0 / 2.0, s.pill.1);
    // Crests with a valley after each; the softening makes one long curve of them. They stay clear of the corners.
    let calm = s.waves.iter().all(|v| *v < LEAST);
    let sea = |i: usize| {
        let x = w + CLEAR + i as f32 * STEP / 2.0;
        let deep = if i % 2 == 1 { s.waves[i / 2] } else { 0.12 * s.waves[(i / 2).min(WAVES - 1)] * (i > 0) as u8 as f32 };
        (x, t + if i == 2 * WAVES { 0.0 } else { deep })
    };
    let reach = w + CLEAR + WAVES as f32 * STEP;
    let sea: Vec<(f32, f32)> = if calm || reach > c - l - 40.0 { vec![] } else { (0..=2 * WAVES).map(sea).collect() };
    p.extend(sea.iter().rev().map(|q| at(c - q.0, q.1, 60.0)));
    if d > LEAST {
        let q = lean(d);
        p.extend([at(c - w - q, t, 30.0), at(c - w + q, t + d, 32.0), at(c + w - q, t + d, 32.0), at(c + w + q, t, 30.0)]);
    }
    // Where a panel hangs from the bar there is no edge that could swing, and next to it the crests sink as it grows.
    let end = if s.quick.1 > LEAST { r - s.quick.0 - 40.0 } else { f32::MAX };
    let sunk = (s.quick.1 / 40.0).min(1.0);
    p.extend(sea.iter().filter(|q| c + q.0 < end).map(|q| {
        let near = ((end - c - q.0) / STEP).clamp(0.0, 1.0);
        at(c + q.0, t + (q.1 - t) * (1.0 - sunk * (1.0 - near)), 60.0)
    }));
    let (w, d) = s.quick;
    if d > LEAST {
        let q = lean(d);
        p.extend([at(r - w - q, t, 26.0), at(r - w + q, t + d, 34.0), at(r, t + d, 26.0)]);
    } else {
        p.push(at(r, t, 26.0));
    }
    let (d, h) = s.level;
    if d > LEAST {
        let y = s.h / 2.0;
        let q = lean(d);
        p.extend([at(r, y - h / 2.0 - q, 24.0), at(r - d, y - h / 2.0 + q, 24.0), at(r - d, y + h / 2.0 - q, 24.0), at(r, y + h / 2.0 + q, 24.0)]);
    }
    p.push(at(r, b, 26.0));
    let (w, d) = (s.dock.0 / 2.0, s.dock.1);
    let (from, to, up) = s.bud;
    if d > LEAST && up > LEAST && to - from > LEAST {
        p.extend(budding(c - w, c + w, d, (from, to, up), b));
    } else if d > LEAST {
        let q = lean(d);
        p.extend([at(c + w + q, b, 24.0), at(c + w - q, b - d, 32.0), at(c - w + q, b - d, 32.0), at(c - w - q, b, 24.0)]);
    }
    p.push(at(l, b, 26.0));
    if s.round > 0.0 {
        p.iter_mut().for_each(|c| c.r *= s.round);
    }
    p
}

/// A step of the dock and its bud that is narrower than this turns into a slope, or the line would have a nick in it.
const STEPS: f32 = 48.0;

/// The dock and what swells out of it, as one: both stand on the lower edge at `b`, so where the bud is wider than the dock it
/// reaches down to the edge. From right to left, as the outline runs there.
fn budding(left: f32, right: f32, d: f32, (from, to, up): (f32, f32, f32), b: f32) -> Vec<Corner> {
    let top = b - d - up;
    let (tall, low, q) = (lean(d + up), lean(up), lean(d));
    // One side, seen as the right one: `edge` of the dock and of the bud, `way` 1.0 to the right and -1.0 to the left. From the
    // lower edge upwards.
    let side = |edge: f32, mine: f32, way: f32| -> Vec<Corner> {
        let inside = (edge - mine) * way;
        if inside <= 0.0 {
            return vec![at(mine + tall * way, b, 24.0), at(mine - tall * way, top, 32.0)];
        }
        let mut p = vec![at(edge + q * way, b, 24.0), at(edge - q * way, b - d, 32.0)];
        let lift = (STEPS - inside).clamp(0.0, up);
        // The corner inside the step. Where it would come to stand right above the end of the dock, one slope does it all.
        let wide = (inside - q - low).max(0.0);
        if lift < up || wide >= up.min(STEPS) / 2.0 {
            p.push(at(mine + low.min(inside - q) * way, b - d - lift, 24.0));
        }
        p.push(at(mine - low * way, top, 32.0));
        p
    };
    let mut all = side(right, to, 1.0);
    all.extend(side(left, from, -1.0).into_iter().rev());
    all
}

/// Half of the S; the other half is the same, turned around. The same shape is in `res/icon.svg`.
const MARK: [[f32; 8]; 6] = [
    [0.0, 0.305, 0.0, 0.110, 0.119, 0.0, 0.330, 0.0],
    [0.890, 0.0, 0.951, 0.0, 1.0, 0.049, 1.0, 0.110],
    [1.0, 0.110, 1.0, 0.171, 0.951, 0.220, 0.890, 0.220],
    [0.385, 0.220, 0.338, 0.220, 0.300, 0.258, 0.300, 0.305],
    [0.300, 0.305, 0.300, 0.352, 0.338, 0.390, 0.385, 0.390],
    [0.670, 0.390, 0.881, 0.390, 1.0, 0.500, 1.0, 0.695],
];
pub fn mark(r: crate::base::rect::Rect) -> Vec<Bend> {
    let half = |turned: bool| {
        MARK.iter().map(move |b| {
            let at = |i: usize| {
                let (x, y) = if turned { (1.0 - b[i], 1.0 - b[i + 1]) } else { (b[i], b[i + 1]) };
                (r.x + x * r.w, r.y + y * r.h)
            };
            Bend { from: at(0), c1: at(2), c2: at(4), to: at(6) }
        })
    };
    half(false).chain(half(true)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shape() -> Shape {
        Shape { w: 1920.0, h: 1080.0, bar: 44.0, side: 10.0, ..Default::default() }
    }
    fn area(p: &[Bend]) -> f32 {
        let v: Vec<_> = p.iter().flat_map(|b| [b.from, b.to]).collect();
        (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() / 2.0
    }
    #[test]
    fn grows_from_nothing_without_a_jump() {
        let flat = area(&soften(&outline(&shape())));
        for d in [0.0, 0.04, 0.06, 0.2, 1.0] {
            let s = Shape { pill: (300.0, d), quick: (200.0, d), dock: (500.0, d), level: (d, 250.0), ..shape() };
            let now = area(&soften(&outline(&s)));
            assert!((flat - now).abs() <= 1300.0 * d + 1.0, "{d}: {flat} {now}");
        }
    }
    #[test]
    fn waves_start_from_a_flat_edge() {
        let flat = area(&soften(&outline(&shape())));
        for d in [0.04, 0.06, 1.0, 14.0] {
            let s = Shape { pill: (300.0, 0.0), waves: [d; WAVES], ..shape() };
            let now = area(&soften(&outline(&s)));
            assert!((flat - now).abs() <= 2.0 * WAVES as f32 * STEP * d, "{d}: {flat} {now}");
        }
    }
    #[test]
    fn a_bud_grows_out_of_the_dock_without_a_jump() {
        let base = Shape { dock: (500.0, 66.0), ..shape() };
        let flat = area(&soften(&outline(&base)));
        for up in [0.0, 0.04, 0.06, 1.0] {
            let s = Shape { bud: (900.0, 1100.0, up), ..base };
            let now = area(&soften(&outline(&s)));
            assert!((flat - now).abs() <= 500.0 * up + 1.0, "{up}: {flat} {now}");
        }
        // Past the end of the dock it reaches down to the edge of the screen, from nothing: no step appears at once.
        let near = |to: f32| area(&soften(&outline(&Shape { bud: (900.0, to, 180.0), ..base })));
        for edge in [1209.0, 1210.0, 1211.0] {
            assert!((near(edge) - near(edge + 0.5)).abs() < 400.0, "{edge}: {} {}", near(edge), near(edge + 0.5));
        }
    }
    #[test]
    fn a_bud_is_never_sharp() {
        let (c, w) = (960.0, 500.0);
        for up in [2.0, 6.0, 20.0, 60.0, 190.0, 500.0] {
            // Well inside the dock, about to reach its end, at its end, beyond it, and wider than all of it.
            for (from, to) in
                [(860.0, 1060.0), (800.0, c + w / 2.0 - 40.0), (800.0, c + w / 2.0 - 20.0), (800.0, c + w / 2.0 - 3.0), (800.0, c + w / 2.0), (700.0, 1500.0), (300.0, 1620.0)]
            {
                let s = Shape { dock: (w, 66.0), bud: (from, to, up), ..shape() };
                smooth_everywhere(&s, &format!("{from} {to} {up}"));
            }
        }
    }

    /// How sharply the line turns, at worst, over any six pixels of it.
    #[test]
    fn nothing_is_ever_sharp() {
        use crate::prefs::ROUND;
        let calm = [0.0; WAVES];
        let loud = [20.0; WAVES];
        let kinds = [(1920.0, calm, 0.0), (1920.0, loud, 0.0), (1536.0, loud, 0.0), (1280.0, loud, 0.0), (1920.0, calm, ROUND.0), (1280.0, loud, ROUND.0), (1920.0, calm, ROUND.1)];
        for (k, w, waves, round) in (1..=130).flat_map(|k| kinds.map(|(w, waves, round)| (k, w, waves, round))) {
            let d = k as f32 * 2.0;
            // While the sea is up the pill rests.
            let pill = if waves == calm { (300.0 + d, d) } else { (300.0, 0.0) };
            let s = Shape { w, waves, round, pill, quick: (210.0 + d, d), dock: (500.0, d), level: (d.min(62.0), 250.0), ..shape() };
            smooth_everywhere(&s, &format!("{d} deep"));
        }
    }
    fn smooth_everywhere(s: &Shape, what: &str) {
        let mut line = vec![];
        for b in soften(&outline(s)) {
            for i in 0..=40 {
                let (t, u) = (i as f32 / 40.0, 1.0 - i as f32 / 40.0);
                let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                line.push((f(b.from.0, b.c1.0, b.c2.0, b.to.0), f(b.from.1, b.c1.1, b.c2.1, b.to.1)));
            }
        }
        for i in 0..line.len() {
            let back = (0..line.len()).map(|j| line[(i + line.len() - j) % line.len()]).find(|q| (q.0 - line[i].0).hypot(q.1 - line[i].1) > 3.0).unwrap();
            let on = (0..line.len()).map(|j| line[(i + j) % line.len()]).find(|q| (q.0 - line[i].0).hypot(q.1 - line[i].1) > 3.0).unwrap();
            let (a, b) = ((line[i].0 - back.0, line[i].1 - back.1), (on.0 - line[i].0, on.1 - line[i].1));
            let turn = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1).abs().to_degrees();
            assert!(turn < 40.0, "{what}: {turn:.0} degrees at {:?}", line[i]);
        }
    }
    #[test]
    fn curves_stay_on_their_sides() {
        for d in [0.0, 0.3, 7.0, 60.0, 400.0] {
            let s = Shape { pill: (700.0, d), quick: (400.0, d), dock: (660.0, d), level: (60.0, 250.0), side: 0.0, ..shape() };
            let p = outline(&s);
            for (i, b) in soften(&p).iter().enumerate() {
                for q in [b.from, b.c1, b.c2, b.to] {
                    assert!(q.0.is_finite() && q.1.is_finite());
                    let near = [p[(i + p.len() - 1) % p.len()], p[i], p[(i + 1) % p.len()]];
                    let (x0, x1) = near.iter().fold((f32::MAX, f32::MIN), |a, c| (a.0.min(c.x), a.1.max(c.x)));
                    let (y0, y1) = near.iter().fold((f32::MAX, f32::MIN), |a, c| (a.0.min(c.y), a.1.max(c.y)));
                    assert!(q.0 >= x0 - 0.01 && q.0 <= x1 + 0.01 && q.1 >= y0 - 0.01 && q.1 <= y1 + 0.01);
                }
            }
        }
    }
}
