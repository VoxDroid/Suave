//! What steps back when the bar is too short for everything: on a small screen, or on one where everything is drawn large. One thing after
//! another goes, always one that helps where it is tight, and comes back when there is room for it again.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// The figures beside the rings, and what goes over the network.
    Figures,
    Weather,
    Date,
    /// The rings themselves.
    Rings,
    /// What begins soon, beside the date.
    Soon,
    Desktops,
}
/// Which side of the middle piece it is tight on, and in which order things go there. The date is in the middle and helps both.
const FIRST: [Step; 3] = [Step::Date, Step::Soon, Step::Desktops];
const LAST: [Step; 5] = [Step::Figures, Step::Weather, Step::Date, Step::Rings, Step::Soon];
/// So much more room than needed has to be there before something comes back, or it would come and go.
const SPARE: f32 = 8.0;

#[derive(Default, Debug)]
pub struct Crowd {
    gone: Vec<Step>,
    /// How much room each of them has given, before and after the middle.
    given: Vec<(f32, f32)>,
    /// How much there was before the last one went, until it is known what that gave.
    before: Option<(f32, f32)>,
    /// How much is left on either side now.
    pub left: (f32, f32),
    /// What was wanted in the bar when that was seen.
    wanted: u64,
}
impl Crowd {
    /// Has everything gone that can?
    #[cfg(feature = "tour")]
    pub fn all_gone(&self) -> bool {
        LAST.iter().chain(&FIRST).all(|s| self.without(*s))
    }
    /// Something else is wanted in the bar, or it is another bar: what each has given says little about now, so what has gone may try again.
    /// If there is still no room it goes at once, and what it gives is known anew.
    pub fn wants(&mut self, what: u64) {
        if self.wanted != what {
            self.wanted = what;
            self.given.fill((0.0, 0.0));
        }
    }
    pub fn without(&self, s: Step) -> bool {
        self.gone.contains(&s)
    }
    /// After a picture: so much room is left on either side of the middle piece, less than nothing where they would touch. Says whether
    /// something has gone or come back, which takes another picture.
    pub fn see(&mut self, first: f32, last: f32) -> bool {
        self.left = (first, last);
        if let Some((f, l)) = self.before.take() {
            self.given.push(((first - f).max(0.0), (last - l).max(0.0)));
        }
        let next = |of: &[Step], gone: &[Step]| of.iter().find(|s| !gone.contains(s)).copied();
        let go = if last < 0.0 { next(&LAST, &self.gone) } else { None }.or(if first < 0.0 { next(&FIRST, &self.gone) } else { None });
        if let Some(s) = go {
            self.gone.push(s);
            self.before = Some((first, last));
            return true;
        }
        match self.given.last() {
            Some((f, l)) if first >= 0.0 && last >= 0.0 && first - f >= SPARE && last - l >= SPARE => {
                self.given.pop();
                self.gone.pop();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A bar that is so long, with things of these widths: what stands before the middle, in it, and after it.
    fn left(c: &Crowd, long: f32) -> (f32, f32) {
        let has = |s: Step, w: f32| if c.without(s) { 0.0 } else { w };
        let first = 50.0 + has(Step::Desktops, 116.0);
        let middle = 100.0 + has(Step::Date, 90.0) + has(Step::Soon, 80.0);
        let last = 210.0 + if c.without(Step::Rings) { 0.0 } else { 64.0 + has(Step::Figures, 76.0) };
        (long / 2.0 - middle / 2.0 - first, long / 2.0 - middle / 2.0 - last)
    }
    fn rest(c: &mut Crowd, long: f32) -> usize {
        for n in 0..40 {
            let (f, l) = left(c, long);
            if !c.see(f, l) {
                return n;
            }
        }
        panic!("it never comes to rest at {long}: {c:?}");
    }
    #[test]
    fn nothing_touches_as_long_as_something_can_go() {
        let mut c = Crowd::default();
        rest(&mut c, 1920.0);
        assert!(c.gone.is_empty());
        for long in (540..1920).rev().step_by(7) {
            rest(&mut c, long as f32);
            let (f, l) = left(&c, long as f32);
            assert!(f >= 0.0 && l >= 0.0, "{long}: {f} {l} {c:?}");
        }
        // The first to go are the figures, for they only say more exactly what the rings show.
        assert_eq!(c.gone[0], Step::Figures);
        // And with the room all of it comes back.
        for long in (540..1921).step_by(7) {
            rest(&mut c, long as f32);
        }
        rest(&mut c, 1920.0);
        assert!(c.gone.is_empty() && c.given.is_empty(), "{c:?}");
    }
    #[test]
    fn what_has_gone_comes_back_when_something_else_is_taken_out() {
        // Processor and memory with their figures, the date and the weather; then only the processor, whose figure is small.
        let left = |c: &Crowd, all: bool, long: f32| {
            let has = |s: Step, w: f32| if c.without(s) { 0.0 } else { w };
            let last = 210.0 + if all { 128.0 + has(Step::Figures, 190.0) } else { 32.0 + has(Step::Figures, 38.0) };
            (long / 2.0 - 200.0, long / 2.0 - 50.0 - has(Step::Date, 45.0) - last)
        };
        let mut c = Crowd::default();
        let mut rest = |all: bool| {
            c.wants(all as u64);
            let n = (0..40)
                .position(|_| {
                    let (f, l) = left(&c, all, 900.0);
                    !c.see(f, l)
                })
                .expect("it comes to rest");
            (n, c.gone.clone(), left(&c, all, 900.0).1)
        };
        assert_eq!(rest(true).1, [Step::Figures]);
        assert_eq!(rest(false).1, []);
        // Again, and where nothing has changed nothing is tried.
        assert_eq!(rest(true).1, [Step::Figures]);
        assert_eq!(rest(true).0, 0);
    }
    #[test]
    fn a_leap_from_one_screen_to_another_comes_to_rest_too() {
        let mut c = Crowd::default();
        for long in [1920.0, 600.0, 1280.0, 560.0, 853.0, 3840.0, 700.0, 1920.0] {
            rest(&mut c, long);
            let (f, l) = left(&c, long);
            assert!(f >= 0.0 && l >= 0.0, "{long}");
        }
        assert!(c.gone.is_empty());
    }
    #[test]
    fn where_nothing_helps_it_still_comes_to_rest() {
        let mut c = Crowd::default();
        assert!(rest(&mut c, 200.0) <= 6);
        assert_eq!(c.gone.len(), 6);
    }
    #[test]
    fn only_what_helps_goes() {
        // Tight before the middle only: the rings at the other end stay.
        let mut c = Crowd::default();
        assert!(c.see(-5.0, 300.0) && !c.see(40.0, 345.0));
        assert_eq!(c.gone, [Step::Date]);
    }
}
