//! The page about power, and the night light: what is known of both, and what a click does.
use super::*;
use crate::os::explorer::Done;
use crate::os::night::Night;
use crate::os::power::{Mode, Power};
use std::sync::Arc;

const MINUTE: Duration = Duration::from_secs(60);
pub const CROWDED: &str = "suave:room";

/// The box that says how full the battery is, and the row of the three modes.
pub const FULL: f32 = 116.0;
pub const MODES: f32 = 50.0;
pub const GAP: f32 = 8.0;

pub struct Current {
    pub power: Arc<Power>,
    /// None: nothing is known yet, or no screen takes it.
    pub night: Option<Night>,
    /// When to see again whether the screens are as they should be, and whether Explorer still has room.
    pub look: Instant,
    pub room: Instant,
    /// The Explorer it was said of.
    pub said: u32,
    /// How far the line for the warmth has come out.
    pub warming: Spring,
}
impl Current {
    pub fn new() -> Current {
        Current { power: Default::default(), night: None, look: Instant::now() + MINUTE, room: Instant::now() + MINUTE * 3, said: 0, warming: Spring::unit(0.0, 16.0) }
    }
}
impl Shell {
    /// The devices that say how full they are.
    pub fn charged(&self) -> impl Iterator<Item = &os::net::Gadget> {
        self.net.gadgets.iter().filter(|g| g.connected && g.battery.is_some()).take(4)
    }
    /// The modes there is a choice of: with a battery there is one for each way to run.
    pub fn sources(&self) -> Vec<bool> {
        let all: &[bool] = if self.items.battery.is_some() { &[true, false] } else { &[true] };
        all.iter().copied().filter(|m| self.current.power.mode(*m).is_some()).collect()
    }
    /// How long the page is between its ends.
    pub(super) fn power_deep(&self) -> f32 {
        use quick::{FOOT, HEAD, LINE, NAME};
        let there = self.items.battery.is_some();
        let sources = self.sources().len();
        let own = if there { FULL + GAP + self.current.power.cells.len() as f32 * LINE } else { 0.0 };
        let nothing = if !there && sources == 0 { LINE } else { 0.0 };
        let others = self.charged().count();
        let others = if others > 0 { NAME + others as f32 * LINE } else { 0.0 };
        HEAD + own + nothing + sources as f32 * (NAME + MODES) + others + FOOT
    }
    pub(super) fn power_told(&mut self, p: Arc<Power>) {
        self.current.power = p;
        self.dirty = true;
        self.settle();
    }
    /// It is shown at once, and what Windows makes of it comes after.
    pub(super) fn power_mode(&mut self, mains: bool, m: Mode) {
        self.current.power = Arc::new(self.current.power.with(mains, m));
        self.sys.choose_mode(mains, m);
    }
    pub(super) fn night_told(&mut self, n: Option<Night>) {
        // While the hand is on it, the hand knows better how warm it is.
        let held = self.current.night.filter(|_| self.down == Some(Id::Warmth)).map(|n| n.warmth);
        self.current.night = n.map(|n| Night { warmth: held.unwrap_or(n.warmth), ..n });
        self.night_moves();
        self.dirty = true;
        self.settle();
    }
    /// The line for the warmth comes out below the light, or goes.
    fn night_moves(&mut self) {
        let out = self.current.night.is_some_and(|n| n.on) as u8 as f32;
        if self.still || self.open != Some(Panel::Quick) {
            self.current.warming.set(out);
        } else {
            self.current.warming.go(out);
        }
    }
    pub(super) fn night_click(&mut self) {
        let Some(n) = &mut self.current.night else {
            return self.settings("ms-settings:nightlight");
        };
        n.on = !n.on;
        let on = n.on;
        self.sys.night(Some(on), None, self.prefs.evening);
        self.night_moves();
        self.settle();
    }
    pub(super) fn warmth(&mut self, v: f32) {
        if let Some(n) = &mut self.current.night {
            n.warmth = v;
            self.sys.night(None, Some(v), self.prefs.evening);
        }
    }
    /// See that the screens are as warm as was chosen: Windows forgets it when one is plugged in or wakes up, and some games do as well.
    pub fn night_look(&mut self) {
        if self.leads() {
            self.current.look = Instant::now() + MINUTE;
            self.sys.night(None, None, self.prefs.evening);
        }
    }
    /// With every minute of the clock, which wakes us anyway.
    pub(super) fn power_tick(&mut self, now: Instant) {
        if !self.leads() {
            return;
        }
        if now >= self.current.look && (self.prefs.evening || self.current.night.is_some_and(|n| n.on)) {
            self.night_look();
        }
        if now >= self.current.room {
            self.current.room = now + MINUTE * 10;
            self.sys.explorer_full(self.asleep || self.locked);
        }
    }
    /// Said once of each Explorer, and never by itself done anything about: its folder windows would close.
    pub(super) fn crowded(&mut self, explorer: u32) {
        if self.leads() && std::mem::replace(&mut self.current.said, explorer) != explorer {
            self.say("Windows", CROWDED, "The wallpaper may turn black", "Explorer has no room left. Click to start it anew; folder windows close", 30);
        }
    }
    pub(super) fn anew(&mut self, done: Done) {
        let (title, body) = match done {
            Done::Anew => ("Explorer is new", "The wallpaper is back"),
            Done::AtWork => {
                // It may be asked for again.
                self.current.said = 0;
                ("Explorer is copying files", "Nothing was done. This comes again in some minutes")
            }
            Done::Failed => ("Explorer could not be started anew", "Signing out and in again helps as well"),
        };
        self.say("Windows", "suave:done", title, body, 6);
    }
}
