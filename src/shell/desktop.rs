//! Showing the desktop: the windows glide out past the nearest side of their screen, and back to exactly where they were. Meanwhile they
//! are minimised, so that none can be lost (see `os/away.rs`); what is seen to glide are live pictures of them on a stage, as when windows
//! go to their tiles. Tiles keep the places of those that are down.
use super::Shell;
use crate::desk::fly;
use crate::desk::shift::{Move, Shift};
use crate::os::keys::Key;
use crate::os::{self, away, window};
use crate::sys::Msg;
use crate::win;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// So long at most windows are waited for, to go down or to come up.
const PATIENCE: Duration = Duration::from_millis(700);
/// And so long for their pictures to have gone.
const LONGEST: Duration = Duration::from_millis(1600);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    /// The pictures are on their way out, over the windows.
    Out,
    /// The windows go down behind the pictures. `true`: they are wanted back already.
    Down(bool),
    /// They come up, and their pictures come in.
    Back,
}
pub struct Desktop {
    /// Each screen that has windows to move, with its stage.
    stages: Vec<(isize, Shift)>,
    step: Step,
    since: Instant,
    /// Those that move, from the front to the back, with what was seen of each.
    windows: Vec<(isize, RECT)>,
    /// Who gets the keyboard when they are back.
    front: isize,
}

/// Where this window of the screen is when it is out of sight past the nearest side, with `air` for its shadow. Sides come first: of one in
/// the middle it is the left one.
fn aside(at: RECT, screen: RECT, air: i32) -> RECT {
    let (x, y) = ((at.left + at.right) / 2, (at.top + at.bottom) / 2);
    let part = |d: i32, of: i32| d as f32 / of.max(1) as f32;
    let (wide, tall) = (screen.right - screen.left, screen.bottom - screen.top);
    let ways = [
        (part(x - screen.left, wide), (screen.left - at.right - air, 0)),
        (part(screen.right - x, wide), (screen.right - at.left + air, 0)),
        (part(y - screen.top, tall), (0, screen.top - at.bottom - air)),
        (part(screen.bottom - y, tall), (0, screen.bottom - at.top + air)),
    ];
    let (dx, dy) = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or((0, 0), |w| w.1);
    RECT { left: at.left + dx, top: at.top + dy, right: at.right + dx, bottom: at.bottom + dy }
}

impl Shell {
    /// Win+D, or a corner: the windows go aside, or come back.
    pub fn show_desktop(&mut self) {
        if !self.leads() {
            // The windows of all screens go and come together.
            return self.sys.lead(Msg::Key(Key::Desktop));
        }
        match self.desktop.as_ref().map(|d| d.step) {
            Some(Step::Out) => return self.turn_back(),
            Some(Step::Down(again)) => {
                if let Some(d) = &mut self.desktop {
                    d.step = Step::Down(!again);
                }
                return;
            }
            Some(Step::Back) => self.desktop_end(),
            None => {}
        }
        let down = away::here();
        if down.is_empty() {
            self.windows_down();
        } else {
            self.windows_back(down, None);
        }
    }
    /// Is anything shown in place of the windows just now?
    pub(crate) fn desktop_moves(&self) -> bool {
        self.desktop.is_some()
    }
    /// This window is wanted while the desktop is shown: all of them come back, and it gets the keyboard. False: it is none of those.
    pub(crate) fn desktop_wants(&mut self, h: isize) -> bool {
        if let Some(d) = self.desktop.as_mut().filter(|d| d.windows.iter().any(|w| w.0 == h)) {
            d.front = h;
            match d.step {
                Step::Back => {}
                Step::Down(_) => d.step = Step::Down(true),
                Step::Out => self.turn_back(),
            }
            return true;
        }
        if !away::is(h) {
            return false;
        }
        if !self.leads() {
            self.sys.lead(Msg::Key(Key::Desktop));
            return false;
        }
        let down = away::here();
        let here = down.contains(&h);
        if here {
            self.windows_back(down, Some(h));
        }
        here
    }
    /// A window that was not there when the desktop was shown has come to the front: the others are not to be missed beside it.
    pub(crate) fn desktop_watch(&mut self) {
        let Some(known) = &self.known else { return };
        let new = self.wins.iter().any(|w| w.id == self.front && !w.minimised) && !known.contains(&self.front);
        if new && self.desktop.is_none() {
            let down = away::here();
            if !down.is_empty() {
                self.windows_back(down, Some(self.front));
            }
        }
    }
    /// The screens with their rooms, and what a stage of each needs.
    fn stage_on(&mut self, screen: isize) -> Option<(Shift, RECT, f32)> {
        let s = os::screens().into_iter().find(|s| s.id == screen)?;
        let stage = Shift::new((s.x, s.y, s.w, s.h), s.scale, 19.0 * self.prefs.pace, self.g.device()).ok()?;
        Some((stage, RECT { left: s.x, top: s.y, right: s.x + s.w, bottom: s.y + s.h }, s.scale))
    }
    /// Show what `stage` is to show, below what is ours on that screen. False: there is no stage to be had.
    fn stage_go(&self, screen: isize, stage: &mut Shift, moves: &[Move]) -> bool {
        let (face, skin) = if screen == self.monitor.id { (self.show, self.input) } else { win::on_screen(screen) };
        let still = self.stills.iter().find(|t| t.0 == screen).map(|t| &t.1);
        let up = stage.go(moves, face, still);
        if up && skin != 0 {
            win::raise(skin);
        }
        up
    }
    fn windows_down(&mut self) {
        let all = self.stack();
        let down: Vec<isize> = all.iter().filter(|w| !w.minimised && window::takes_orders(w.id) && window::fullscreen(w.id).is_none()).map(|w| w.id).collect();
        let Some(&front) = down.first() else { return };
        self.known = Some(all.iter().map(|w| w.id).collect());
        self.over_drop();
        self.bud_drop();
        self.whole.switch = None;
        if self.open.is_some() {
            self.show(None);
        }
        let windows: Vec<(isize, RECT)> = down.iter().filter_map(|h| Some((*h, fly::sizes(*h)?.0))).collect();
        let mut stages = vec![];
        if !self.still && !self.hidden {
            let mut screens: Vec<isize> = down.iter().map(|h| os::screen_of(*h)).collect();
            screens.sort_unstable();
            screens.dedup();
            for on in screens {
                let Some((mut stage, all, scale)) = self.stage_on(on) else { continue };
                let air = (88.0 * scale) as i32;
                let moves: Vec<Move> = windows.iter().filter(|w| os::screen_of(w.0) == on).map(|w| Move { h: w.0, to: aside(w.1, all, air), from: None, leaves: true }).collect();
                stage.held = true;
                if self.stage_go(on, &mut stage, &moves) {
                    stages.push((on, stage));
                }
            }
        }
        // Without Windows' own way of letting them go, which would be seen below the pictures, or instead of them.
        windows.iter().for_each(|w| fly::plain(w.0, true));
        let still = stages.is_empty();
        self.desktop = Some(Desktop { stages, step: Step::Out, since: Instant::now(), windows, front });
        if still {
            self.put_all_down();
        }
        self.dirty = true;
    }
    /// Behind their pictures, from the back to the front.
    fn put_all_down(&mut self) {
        let Some(d) = &mut self.desktop else { return };
        d.windows.iter().rev().for_each(|w| _ = away::put(w.0));
        (d.step, d.since) = (Step::Down(false), Instant::now());
    }
    /// Asked again while the pictures are on their way out: they turn round, and nothing has happened to the windows.
    fn turn_back(&mut self) {
        let Some(mut d) = self.desktop.take() else { return };
        for (on, stage) in &mut d.stages {
            let moves: Vec<Move> = d.windows.iter().filter(|w| os::screen_of(w.0) == *on).map(|w| Move { h: w.0, to: w.1, from: None, leaves: false }).collect();
            self.stage_go(*on, stage, &moves);
        }
        (d.step, d.since) = (Step::Back, Instant::now());
        self.known = None;
        self.desktop = Some(d);
        self.dirty = true;
    }
    fn windows_back(&mut self, down: Vec<isize>, want: Option<isize>) {
        let Some(&first) = down.first() else { return };
        let front = want.unwrap_or(first);
        self.known = None;
        let windows: Vec<(isize, RECT)> = down.iter().filter_map(|h| Some((*h, window::will_stand(*h)?.0))).collect();
        let mut stages: Vec<(isize, Shift)> = vec![];
        if !self.still && !self.hidden {
            for w in &windows {
                let on = os::screen_of(w.0);
                if !stages.iter().any(|s| s.0 == on) {
                    let Some((mut stage, ..)) = self.stage_on(on) else { continue };
                    stage.held = true;
                    if self.stage_go(on, &mut stage, &[]) {
                        stages.push((on, stage));
                    }
                }
                let screen = os::screens().into_iter().find(|s| s.id == on);
                if let (Some((_, stage)), Some(s)) = (stages.iter_mut().find(|s| s.0 == on), screen) {
                    stage.expect(w.0, aside(w.1, RECT { left: s.x, top: s.y, right: s.x + s.w, bottom: s.y + s.h }, (88.0 * s.scale) as i32));
                }
            }
        }
        windows.iter().for_each(|w| fly::plain(w.0, true));
        down.iter().rev().for_each(|h| away::back(*h));
        self.desktop = Some(Desktop { stages, step: Step::Back, since: Instant::now(), windows, front });
        self.dirty = true;
    }
    /// One picture.
    pub(crate) fn desktop_step(&mut self, dt: f32) {
        let Some(d) = &mut self.desktop else { return };
        let waited = d.since.elapsed();
        match d.step {
            Step::Out => {
                if d.stages.iter().all(|s| s.1.rested()) || waited > LONGEST {
                    self.put_all_down();
                }
            }
            Step::Down(_) => {
                if d.windows.iter().all(|w| window::minimised(w.0) || !window::exists(w.0)) || waited > PATIENCE {
                    d.stages.iter_mut().for_each(|s| s.1.held = false);
                }
            }
            Step::Back => {
                let there = d.stages.iter().all(|s| s.1.all_come() && s.1.rested()) && d.windows.iter().all(|w| !window::minimised(w.0));
                if there || waited > LONGEST {
                    d.stages.iter_mut().for_each(|s| s.1.held = false);
                }
            }
        }
        let Some(d) = &mut self.desktop else { return };
        d.stages.retain_mut(|s| s.1.step(dt));
        // Without a stage there is nothing to wait for but the windows.
        let done = d.stages.is_empty()
            && match d.step {
                Step::Out => false,
                Step::Down(_) => d.windows.iter().all(|w| window::minimised(w.0) || !window::exists(w.0)) || d.since.elapsed() > PATIENCE,
                Step::Back => d.windows.iter().all(|w| !window::minimised(w.0)) || d.since.elapsed() > PATIENCE,
            };
        if done {
            let again = d.step == Step::Down(true);
            let back = d.step == Step::Back;
            let front = d.front;
            self.desktop_over();
            if again {
                self.show_desktop();
            } else if back {
                window::focus(front);
                self.look_soon(60);
                self.look_soon(260);
            } else {
                self.look_soon(60);
            }
        }
    }
    /// The stages go, and Windows has its own ways with the windows again.
    fn desktop_over(&mut self) {
        if let Some(d) = self.desktop.take() {
            for w in &d.windows {
                fly::plain(w.0, false);
                away::forget(w.0);
            }
            self.dirty = true;
        }
    }
    /// At once, without a movement: the screen goes dark or changes, or something else takes its place.
    pub(crate) fn desktop_end(&mut self) {
        if self.desktop.as_ref().is_some_and(|d| d.step == Step::Out) {
            self.put_all_down();
        }
        self.desktop_over();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_goes_out_past_the_side_it_is_nearest_to() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let screen = r(1920, 0, 3840, 1080);
        // The left half goes left, the right half right, with the air for its shadow.
        assert_eq!(aside(r(1930, 50, 2870, 1070), screen, 88), r(892, 50, 1832, 1070));
        assert_eq!(aside(r(2890, 50, 3830, 1070), screen, 88), r(3928, 50, 4868, 1070));
        // A flat one at the top goes up, a flat one at the bottom down.
        assert_eq!(aside(r(2400, 50, 3360, 300), screen, 0), r(2400, -250, 3360, 0));
        assert_eq!(aside(r(2400, 800, 3360, 1070), screen, 0), r(2400, 1080, 3360, 1350));
        // One that fills the screen goes to the left.
        assert_eq!(aside(screen, screen, 0), r(0, 0, 1920, 1080));
    }
}
