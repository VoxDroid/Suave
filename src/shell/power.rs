//! The page about power, and the night light: what is known of both, and what a click does.
use super::*;
use crate::os::night::Night;
use crate::os::power::{Mode, Power};
use std::sync::Arc;

/// The box that says how full the battery is, and the row of the three modes.
pub const FULL: f32 = 116.0;
pub const MODES: f32 = 50.0;
pub const GAP: f32 = 8.0;

pub struct Current {
    pub power: Arc<Power>,
    /// None: this Windows keeps the night light in a way that is not known here.
    pub night: Option<Night>,
    /// How far the line for the warmth has come out.
    pub warming: Spring,
}
impl Current {
    pub fn new() -> Current {
        Current { power: Default::default(), night: None, warming: Spring::unit(0.0, 16.0) }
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
        self.sys.night(Some(on), None);
        self.night_moves();
        self.settle();
    }
    pub(super) fn warmth(&mut self, v: f32) {
        if let Some(n) = &mut self.current.night {
            n.warmth = v;
            self.sys.night(None, Some(v));
        }
    }
}
