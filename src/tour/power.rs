//! The page about power with made-up batteries, the tiles of quick settings, and the night light. Nothing of it reaches Windows.
use super::Do::*;
use super::*;
use crate::os::battery::Battery;
use crate::os::net::Gadget;
use crate::os::night::Night;
use crate::os::power::{Cell, Mode, Power};
use std::sync::Arc;

fn page(s: &Shell) -> bool {
    s.open == Some(Panel::Quick) && s.page == Page::Power
}
fn cell(now: u32, rate: i32) -> Cell {
    Cell { now: Some(now), full: 51_900, new: 57_000, rate: Some(rate), cycles: 212, relative: false }
}
fn power(cells: Vec<Cell>, saver: bool) -> Msg {
    Msg::Power(Arc::new(Power { cells, mains: Some(Mode::Fast), alone: Some(Mode::Balanced), saver }))
}
fn battery(percent: u8, plugged: bool, left: Option<u32>) -> Option<Battery> {
    Some(Battery { percent, charging: plugged && percent < 100, plugged, left })
}
fn night(s: &Shell) -> Option<bool> {
    s.current.night.map(|n| n.on)
}

/// For the pictures of the project page.
pub fn show(s: &mut Shell) {
    s.quick(Page::Power);
    s.on_battery(battery(64, false, Some(11_520)));
    s.message(power(vec![cell(33_200, -8400)], false));
    s.net.gadgets = vec![Gadget { name: "Headphones".into(), connected: true, battery: Some(70) }];
    s.settle();
}
pub fn show_over(s: &mut Shell) {
    s.on_battery(None);
    s.net.gadgets.clear();
    s.show(None);
}

pub fn steps() -> Vec<Do> {
    vec![
        Round("power"),
        Until(|s| !s.apps.apps.is_empty()),
        Now(|s| {
            as_made(s);
            lit(s, true);
            s.on_battery(None);
            s.message(Msg::Night(Some(Night { on: false, warmth: 0.48 })));
        }),
        Dress("dusk"),
        Wait(1200),
        Part("quick"),
        Now(|s| s.show(Some(Panel::Quick))),
        Wait(900),
        Check("quick settings are as deep as they say", roomy),
        Shot("90-quick"),
        Check("the night light goes on", |s| s.poke(&Id::Night) && night(s) == Some(true) && s.current.warming.goal == 1.0),
        Wait(90),
        Shot("91-warmth-mid"),
        Wait(900),
        Check("with the warmth below the light", |s| roomy(s) && s.spots.iter().any(|p| p.0 == Id::Warmth)),
        Shot("92-warmth"),
        Check("the wheel changes it", |s| {
            let was = s.current.night.map(|n| n.warmth);
            let Some((x, y)) = middle_of(s, &Id::Warmth) else { return false };
            s.event(Ev::Move(x, y));
            s.event(Ev::Wheel(120, x, y));
            s.current.night.map(|n| n.warmth) > was
        }),
        Check("a word from Windows is taken over", |s| {
            s.message(Msg::Night(Some(Night { on: true, warmth: 0.9 })));
            s.current.night.is_some_and(|n| n.warmth == 0.9)
        }),
        Check("and off again", |s| s.poke(&Id::Night) && night(s) == Some(false)),
        Wait(900),
        Check("the line is gone", |s| roomy(s) && !s.spots.iter().any(|p| p.0 == Id::Warmth)),
        Check("quiet can be switched", |s| s.poke(&Id::Set(Opt::Quiet, 0)) && s.prefs.quiet),
        Check("and back", |s| s.poke(&Id::Set(Opt::Quiet, 0)) && !s.prefs.quiet),
        Check("the way to the resources", |s| s.poke(&Id::Go(Page::Load)) && s.page == Page::Load),
        Wait(700),
        Check("and back again", |s| s.poke(&Id::Back) && s.page == Page::Main),
        Wait(700),
        Part("power"),
        Check("the way to the page about power", |s| s.poke(&Id::Go(Page::Power)) && page(s)),
        Wait(900),
        Check("before anything is known it is as deep as it says", roomy),
        Shot("93-nothing-known"),
        Now(|s| s.message(power(vec![], false))),
        Wait(900),
        Check("without a battery there is the mode alone", |s| roomy(s) && s.sources() == [true]),
        Shot("94-no-battery"),
        Check("a mode can be chosen", |s| s.poke(&Id::PowerMode(true, Mode::Balanced)) && s.current.power.mains == Some(Mode::Balanced)),
        Now(|s| {
            s.on_battery(battery(64, false, Some(11_520)));
            s.message(power(vec![cell(33_200, -8400)], false));
        }),
        Wait(900),
        Check("with a battery there are two", |s| roomy(s) && s.sources() == [true, false]),
        Shot("95-battery"),
        Check("the one on battery is another", |s| {
            s.poke(&Id::PowerMode(false, Mode::Efficient)) && s.current.power.alone == Some(Mode::Efficient) && s.current.power.mains == Some(Mode::Fast)
        }),
        Now(|s| {
            s.on_battery(battery(82, true, None));
            s.message(power(vec![cell(42_500, 31_000), cell(20_000, 0)], false));
            s.net.gadgets = vec![Gadget { name: "Headphones".into(), connected: true, battery: Some(70) }, Gadget { name: "Mouse".into(), connected: false, battery: Some(20) }];
            s.settle();
        }),
        Wait(900),
        Check("two batteries, and a device that is connected", |s| roomy(s) && s.charged().count() == 1),
        Shot("96-two"),
        Now(|s| {
            s.on_battery(battery(9, false, Some(1500)));
            s.message(power(vec![cell(4600, -11_000)], true));
            lit(s, false);
        }),
        Wait(1200),
        Check("nearly empty it fits as well", roomy),
        Shot("97-low"),
        Now(|s| s.show(None)),
        Wait(600),
        Check("the battery in the bar opens the page", |s| s.poke(&Id::Battery) && page(s)),
        Wait(700),
        Check("the back button leads to everything", |s| s.poke(&Id::Back) && s.page == Page::Main),
        Wait(700),
        Check("its line there leads to the page again", |s| roomy(s) && s.poke(&Id::Battery) && page(s)),
        Wait(300),
        Now(|s| s.show(None)),
        Wait(500),
    ]
}
