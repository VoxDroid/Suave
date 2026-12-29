//! The weather in the bar and on its page. Asked by the head that leads, at most every half hour, and only while a town is chosen, it stands in
//! the bar and somebody can see it.
use super::*;
use crate::agenda::Typing;
use crate::base::towns::{self, Spot};
use crate::base::weather::{self, Forecast};
use crate::prefs::Degrees;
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
pub const FIELD: f32 = 36.0;
pub const CHIPS: f32 = 44.0;
pub const NOTE: f32 = 44.0;

pub struct Weather {
    pub spot: Option<Spot>,
    now: Option<Arc<Forecast>>,
    /// When it came, in seconds since 1970 in Greenwich.
    at: i64,
    pub failed: Option<&'static str>,
    asking: bool,
    /// Not before this.
    next: Option<Instant>,
    /// What is typed to find a town.
    pub town: Field,
    pub fahrenheit: bool,
}
impl Weather {
    pub fn new() -> Weather {
        Weather { spot: None, now: None, at: 0, failed: None, asking: false, next: None, town: Field::default(), fahrenheit: false }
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
            let w = &mut self.weather;
            // An answer that is under way is about the town there was.
            (w.spot, w.now, w.failed, w.asking, w.next) = (spot, None, None, false, None);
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
        let asks = self.leads() && !self.discreet && w.spot.is_some() && !w.asking && !self.hidden_or_unseen();
        asks.then(|| w.next.unwrap_or(self.next_due))
    }
    pub(super) fn weather_look(&mut self) {
        let now = Instant::now();
        let Some(spot) = self.weather.spot.clone().filter(|_| self.weather_due().is_some_and(|t| t <= now)) else { return };
        self.weather.asking = true;
        self.sys.weather(spot);
    }
    pub(super) fn weather_told(&mut self, about: Spot, got: std::result::Result<Arc<Forecast>, &'static str>) {
        if self.weather.spot.as_ref() != Some(&about) {
            return;
        }
        if self.leads() {
            self.sys.tell_others(Msg::Weather(about, got.clone()));
        }
        let w = &mut self.weather;
        w.asking = false;
        w.next = Some(Instant::now() + if got.is_ok() { EVERY } else { AGAIN });
        match got {
            Ok(f) => (w.now, w.at, w.failed) = (Some(f), greenwich(), None),
            Err(why) => w.failed = Some(why),
        }
        self.dirty = true;
        self.settle();
    }
    /// For another head that has just come.
    pub(super) fn weather_said(&self) -> Option<Msg> {
        Some(Msg::Weather(self.weather.spot.clone()?, Ok(self.weather.known()?.clone())))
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
        HEAD + told + NAME + FIELD + self.weather.answers().len().div_ceil(3) as f32 * CHIPS + FOOT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
