//! The weather in the bar and on its page. Asked by the head that leads, at most every half hour, and only while a town is chosen, it stands in
//! the bar and somebody can see it.
use super::*;
use crate::agenda::Typing;
use crate::base::towns::{self, Spot};
use crate::base::weather::{self, Forecast};
use crate::prefs::Degrees;
use crate::view::crowd::Step;
use std::sync::Arc;

const EVERY: Duration = Duration::from_secs(30 * 60);
/// So long after it did not work.
const AGAIN: Duration = Duration::from_secs(5 * 60);
/// What is older says nothing about now.
const OLD: i64 = 3 * 3600;
/// So many towns are offered.
pub const OFFERED: usize = 6;

/// What a page of it is made of.
pub const NOW: f32 = 116.0;
pub const HOURS: f32 = 128.0;
pub const DAY: f32 = 38.0;
pub const GAP: f32 = 8.0;
/// What the choice of the degrees needs above and below the name of the town field, beside which it stands.
pub const UNITS: f32 = 14.0;
pub const FIELD: f32 = 36.0;
pub const CHIPS: f32 = 44.0;
pub const NOTE: f32 = 44.0;

pub struct Weather {
    pub spot: Option<Spot>,
    now: Option<Arc<Forecast>>,
    /// When it came, in seconds since 1970 in Greenwich.
    at: i64,
    pub failed: Option<&'static str>,
    /// The towns that an answer is on its way about.
    asking: Vec<Spot>,
    /// Not before this.
    next: Option<Instant>,
    /// What was told of the last towns, so that going back to one asks nobody.
    kept: Vec<(Spot, i64, Arc<Forecast>)>,
    /// What is typed to find a town.
    pub town: Field,
    pub fahrenheit: bool,
}
impl Weather {
    pub fn new() -> Weather {
        Weather { spot: None, now: None, at: 0, failed: None, asking: vec![], next: None, kept: vec![], town: Field::default(), fahrenheit: false }
    }
    /// When to ask again. A clock that was put back makes what is known one from the future, which says nothing about now.
    fn due(&self) -> Option<Instant> {
        if self.failed.is_none() && self.at > greenwich() + 60 {
            return self.next.map(|_| Instant::now());
        }
        self.next
    }
    /// Another town, or none. What was told of it lately still counts.
    fn turn_to(&mut self, spot: Option<Spot>) {
        let fresh = |at: i64| (0..EVERY.as_secs() as i64).contains(&(greenwich() - at));
        let kept = spot.as_ref().and_then(|s| self.kept.iter().find(|k| k.0 == *s && fresh(k.1)).cloned());
        (self.spot, self.now, self.at, self.failed) = (spot, None, 0, None);
        let mut wait = Duration::ZERO;
        if let Some((_, at, f)) = kept {
            (self.now, self.at) = (Some(f), at);
            wait = EVERY.saturating_sub(Duration::from_secs((greenwich() - at).max(0) as u64));
        }
        self.next = Some(Instant::now() + wait);
    }
    fn told(&mut self, about: Spot, at: i64, got: std::result::Result<Arc<Forecast>, &'static str>) {
        self.asking.retain(|s| *s != about);
        if let Ok(f) = &got {
            self.kept.retain(|k| k.0 != about);
            self.kept.insert(0, (about.clone(), at, f.clone()));
            self.kept.truncate(8);
        }
        // About a town that was chosen before.
        if self.spot.as_ref() != Some(&about) {
            return;
        }
        self.next = Some(Instant::now() + if got.is_ok() { EVERY } else { AGAIN });
        match got {
            Ok(f) => (self.now, self.at, self.failed) = (Some(f), at, None),
            Err(why) => self.failed = Some(why),
        }
    }
    /// Unless it is too old.
    pub fn known(&self) -> Option<&Arc<Forecast>> {
        self.now.as_ref().filter(|_| (self.at - 60..self.at + OLD).contains(&greenwich()))
    }
    /// "21°"; a stroke while nothing is known.
    pub fn degrees(&self) -> String {
        self.known().map_or_else(|| "\u{2013}\u{b0}".into(), |f| weather::degrees(f.now.warmth, self.fahrenheit))
    }
    pub fn answers(&self) -> Vec<Spot> {
        towns::matching(&self.town.text, OFFERED)
    }
}
/// Seconds since 1970, wherever one is.
pub fn greenwich() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
impl Shell {
    /// The town may be another one, the weather may have come into the bar or gone, or somebody may see it again.
    pub(crate) fn weather_now(&mut self) {
        let spot = if self.prefs.weather { towns::find(&self.prefs.town) } else { None };
        if spot != self.weather.spot {
            self.weather.turn_to(spot);
            // One that is known from before is told of here, for nobody asks for it again.
            if let Some(m) = self.weather_said().filter(|_| self.leads()) {
                self.sys.tell_others(m);
            }
            self.dirty = true;
        }
        self.weather.fahrenheit = match self.prefs.degrees {
            Degrees::Country => os::ways::fahrenheit(),
            d => d == Degrees::Fahrenheit,
        };
        self.weather_look();
    }
    /// When it is time to ask, if at all.
    pub(super) fn weather_due(&self) -> Option<Instant> {
        let w = &self.weather;
        // Behind a film on this screen the bar of another one may still be seen.
        let seen = !self.unseen() && self.leaving.is_none() && (!self.hidden || self.many);
        let asks = self.leads() && !self.discreet && seen && w.spot.as_ref().is_some_and(|s| !w.asking.contains(s));
        // Where the bar has no room for it and nobody looks at the page, nobody is asked either.
        let shown = self.many || !self.crowd.without(Step::Weather) || self.open == Some(Panel::Quick) && self.page == Page::Weather;
        w.due().filter(|_| asks && shown)
    }
    pub(super) fn weather_look(&mut self) {
        // Looked at the clock after it was asked: what is due at once is due now.
        let Some(spot) = self.weather.spot.clone().filter(|_| self.weather_due().is_some_and(|t| t <= Instant::now())) else { return };
        self.weather.asking.push(spot.clone());
        self.sys.weather(spot);
    }
    /// `at`: when it was asked for.
    pub(super) fn weather_told(&mut self, about: Spot, at: i64, got: std::result::Result<Arc<Forecast>, &'static str>) {
        if self.leads() {
            self.sys.tell_others(Msg::Weather(about.clone(), at, got.clone()));
        }
        self.weather.told(about, at, got);
        self.dirty = true;
        self.settle();
    }
    /// For another head that has just come.
    pub(super) fn weather_said(&self) -> Option<Msg> {
        Some(Msg::Weather(self.weather.spot.clone()?, self.weather.at, Ok(self.weather.known()?.clone())))
    }
    /// The page is opened: without a town it waits for one to be typed.
    pub(super) fn weather_page(&mut self) {
        self.weather.town = Field::default();
        self.diary.typing = self.weather.spot.is_none().then_some(Typing::Town);
    }
    /// One of the towns that are offered.
    pub(crate) fn town_pick(&mut self, n: usize) {
        let Some(s) = self.weather.answers().into_iter().nth(n) else { return };
        let was = self.prefs.clone();
        (self.prefs.town, self.prefs.weather) = (s.name, true);
        self.weather.town = Field::default();
        self.diary.typing = None;
        self.apply(&was);
        self.settle();
        self.touch();
    }
    /// How long the page is between its ends.
    pub(super) fn weather_deep(&self) -> f32 {
        use quick::{FOOT, HEAD, NAME};
        let told = match self.weather.known() {
            Some(f) => {
                let now = greenwich();
                let hours = if f.coming(now).count() > 1 { HOURS + GAP } else { 0.0 };
                NOW + GAP + hours + f.ahead_of(now).count() as f32 * DAY
            }
            None => NOTE,
        };
        HEAD + told + NAME + UNITS + FIELD + self.weather.answers().len().div_ceil(3) as f32 * CHIPS + FOOT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn going_back_to_a_town_asks_nobody() {
        let f = Arc::new(weather::read(weather::tests::ANSWER).unwrap());
        let (a, b) = (towns::find("Lisbon"), towns::find("Oslo"));
        let mut w = Weather::new();
        let soon = |w: &Weather| w.next.is_some_and(|t| t <= Instant::now());
        w.turn_to(a.clone());
        assert!(soon(&w) && w.known().is_none());
        w.asking.push(a.clone().unwrap());
        w.turn_to(b.clone());
        // The answer about the first comes only now: it is kept, and not taken for that of the second.
        w.told(a.clone().unwrap(), greenwich() - 60, Ok(f.clone()));
        assert!(w.asking.is_empty() && w.known().is_none() && soon(&w));
        w.told(b.clone().unwrap(), greenwich(), Err("Could not be reached"));
        assert!(w.failed.is_some() && !soon(&w));
        w.turn_to(a.clone());
        assert!(w.known().is_some() && w.failed.is_none() && !soon(&w));
        w.turn_to(None);
        assert!(w.known().is_none());
        // The clock was put back since: at once, unless that has just failed.
        w.turn_to(a.clone());
        w.at = greenwich() + 3600;
        assert!(w.due().is_some_and(|t| t <= Instant::now()));
        w.told(a.clone().unwrap(), greenwich(), Err("Could not be reached"));
        assert!(w.due().is_some_and(|t| t > Instant::now()));
        // Kept for long, it is asked for again.
        w.kept[0].1 -= 3600;
        w.turn_to(a);
        assert!(w.known().is_none() && soon(&w));
    }
    #[test]
    fn what_is_old_is_not_said() {
        let mut w = Weather::new();
        assert_eq!(w.degrees(), "\u{2013}\u{b0}");
        (w.now, w.at) = (Some(Arc::new(weather::read(weather::tests::ANSWER).unwrap())), greenwich());
        assert_eq!(w.degrees(), "-3\u{b0}");
        w.fahrenheit = true;
        assert_eq!(w.degrees(), "26\u{b0}");
        w.at -= OLD + 5;
        assert!(w.known().is_none());
        // A clock that was put back a day.
        w.at = greenwich() + 86_400;
        assert!(w.known().is_none());
    }
}
