//! What the home panel holds beside the music: the month, the list, the timer and the stopwatch, and which of them is up. What
//! they are is in `base`, how they look in `view/planner`. Nothing here runs on its own: the program is woken when what is shown
//! changes, and when a timer ends.
use crate::base::clockwork::{spoken, tenths, written, Stopwatch, Timer, LONGEST};
use crate::base::field::{Field, To};
use crate::base::rect::Rect;
use crate::base::todo::List;
use crate::motion::Spring;
use crate::os::clip;
use crate::os::toast::Toast;
use crate::shell::{Id, Panel, Shell};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The three pages beside the music.
pub const MONTH: usize = 0;
pub const TODO: usize = 1;
pub const TIMER: usize = 2;
/// One line of the list, and how many are seen.
pub const ROW: f32 = 30.0;
pub const ROWS: usize = 5;
pub const VIEW: f32 = ROW * ROWS as f32;
/// The minutes to be had with one click.
pub const PRESETS: [u32; 4] = [1, 5, 10, 25];
/// The source of the notification at the end of a timer, so that a click on it comes back here.
pub const RANG: &str = "suave:timer";
pub const LISTED: &str = "suave:todo";
pub const PICKED: &str = "suave:picked";
/// The end rings at most this often, so far apart.
const RINGS: u8 = 3;
const AGAIN: Duration = Duration::from_secs(8);
/// Further than this, a press on a line of the list pulls it.
const PULL: f32 = 6.0;
const WRITE_AFTER: Duration = Duration::from_millis(600);

/// A line of the list in the hand.
pub struct Grab {
    pub key: u32,
    /// Where the pointer was pressed, and where it took hold of the line, counted from its upper edge.
    from: f32,
    hold: f32,
    pub pulled: bool,
}

/// What the pill says about a timer or the stopwatch.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub text: String,
    /// How much of the ring is drawn.
    pub part: f32,
    pub paused: bool,
    pub done: bool,
}

pub struct Planner {
    pub page: usize,
    pub was: usize,
    pub turn: Spring,
    pub list: List,
    pub field: Field,
    /// Where each line is drawn, by its key.
    pub rows: HashMap<u32, Spring>,
    pub scroll: Spring,
    pub grab: Option<Grab>,
    /// The line ticked last, which passes over the others on its way.
    pub ticked: Option<u32>,
    pub timer: Option<Timer>,
    pub watch: Stopwatch,
    /// The stopwatch is up on the third page, not the timer.
    pub stop: bool,
    /// What the timer would be started with, in seconds.
    pub set: u32,
    /// Minutes being typed.
    typed: String,
    /// How often the end has rung, and when it rings next.
    pub rung: u8,
    ring_at: Option<Instant>,
    /// What the pill and the third page showed last, to know when they have to be drawn again.
    pub drawn: (Option<Tick>, String),
    /// For so many more pictures the pill's time is new.
    pub ticking: u32,
    /// Where the pill shows it, and where the list begins on the screen.
    pub seat: Rect,
    pub top: f32,
    save_at: Option<Instant>,
    /// Something in it was changed since the start.
    changed: bool,
    /// The file has been asked for, and it has come: only then is it written. A tour has none.
    wanted: bool,
    pub loaded: bool,
}
impl Default for Planner {
    fn default() -> Self {
        Self {
            page: MONTH,
            was: MONTH,
            turn: Spring::unit(1.0, 20.0),
            list: List::default(),
            field: Field::default(),
            rows: HashMap::new(),
            scroll: Spring::px(0.0, 24.0),
            grab: None,
            ticked: None,
            timer: None,
            watch: Stopwatch::default(),
            stop: false,
            set: 600,
            typed: String::new(),
            rung: 0,
            ring_at: None,
            drawn: (None, String::new()),
            ticking: 0,
            seat: Rect::default(),
            top: 0.0,
            save_at: None,
            changed: false,
            wanted: false,
            loaded: false,
        }
    }
}
impl Planner {
    pub fn most_scroll(&self) -> f32 {
        (self.list.tasks.len() as f32 * ROW - VIEW).max(0.0)
    }
    /// Send every line to its place; a new one is there at once.
    pub fn reflow(&mut self) {
        let held = self.grab.as_ref().filter(|g| g.pulled).map(|g| g.key);
        for (i, t) in self.list.tasks.iter().enumerate() {
            let at = i as f32 * ROW;
            let s = self.rows.entry(t.key).or_insert_with(|| Spring::px(at, 22.0));
            if held != Some(t.key) && s.goal != at {
                s.go(at);
            }
        }
        let list = &self.list;
        self.rows.retain(|k, _| list.at(*k).is_some());
    }
}

impl Shell {
    fn home_seen(&self) -> bool {
        self.open == Some(Panel::Home) && !self.hidden_or_unseen()
    }
    /// What the pill says, if there is something to say. The stopwatch waits for the timer.
    pub fn tick_now(&self, now: Instant) -> Option<Tick> {
        let p = &self.planner;
        if let Some(t) = &p.timer {
            let (done, secs) = (t.done(now), t.shown(now));
            // The ring moves in steps of a second with the time, or it would be drawn anew all the while.
            let part = if done { 1.0 } else { (secs as f32 / t.total.as_secs_f32()).min(1.0) };
            return Some(Tick { text: written(secs.into()), part, paused: !done && !t.running(), done });
        }
        p.watch.used().then(|| {
            let t = p.watch.passed(now);
            Tick { text: written(t.as_secs()), part: (t.as_secs() % 60) as f32 / 60.0, paused: !p.watch.running(), done: false }
        })
    }
    /// What the third page shows that changes by itself.
    pub fn face_now(&self, now: Instant) -> String {
        let p = &self.planner;
        match (&p.timer, p.stop) {
            (_, true) => tenths(p.watch.passed(now)),
            (Some(t), false) => written(t.shown(now).into()),
            (None, false) => written(p.set.into()),
        }
    }
    /// Time has passed: ring if a timer has run out, write down what waits, and draw again if what is shown is old.
    pub fn planner_tick(&mut self, now: Instant) {
        if self.planner.timer.is_some_and(|t| t.running() && t.done(now)) {
            if let Some(t) = &mut self.planner.timer {
                t.pause(now);
            }
            (self.planner.rung, self.planner.ring_at) = (0, Some(now));
            self.touch();
        }
        if self.planner.ring_at.is_some_and(|t| t <= now) {
            self.ring(now);
        }
        if self.planner.save_at.is_some_and(|t| t <= now) {
            self.planner.save_at = None;
            self.write_list();
        }
        if self.hidden_or_unseen() {
            return;
        }
        let tick = self.tick_now(now);
        if tick != self.planner.drawn.0 {
            // A longer or shorter time needs another width of the pill, and so all of the picture.
            if tick.as_ref().map(|t| t.text.len()) != self.planner.drawn.0.as_ref().map(|t| t.text.len()) {
                self.touch();
            } else {
                self.planner.ticking = crate::gfx::TURNS + 1;
                self.unpaint();
            }
        }
        if self.home_seen() && self.planner.page == TIMER && self.face_now(now) != self.planner.drawn.1 {
            self.touch();
        }
    }
    /// The moments at which something here is due.
    pub fn planner_due(&self, now: Instant) -> impl Iterator<Item = Instant> {
        let p = &self.planner;
        let seen = !self.hidden_or_unseen();
        let timer = p.timer.filter(|t| t.running());
        let page = self.home_seen() && p.page == TIMER;
        let stopwatch = p.watch.next(now, if page && p.stop { 100 } else { 1000 }).filter(|_| seen && (p.timer.is_none() || page && p.stop));
        [timer.and_then(|t| t.end()), timer.and_then(|t| t.next(now)).filter(|_| seen).map(|d| now + d), stopwatch.map(|d| now + d), p.ring_at, p.save_at].into_iter().flatten()
    }
    /// The end of a timer: a sound of Windows, and a notification of our own.
    fn ring(&mut self, now: Instant) {
        let Some(t) = self.planner.timer else {
            self.planner.ring_at = None;
            return;
        };
        self.planner.rung += 1;
        let more = self.planner.rung < RINGS;
        self.planner.ring_at = more.then(|| now + AGAIN);
        if !self.discreet {
            crate::os::sound::ding();
        }
        if !(self.home_seen() && self.planner.page == TIMER) {
            let body = format!("The timer of {} has ended", spoken(t.total.as_secs() as u32));
            let toast = Toast { id: 0, app: "Timer".into(), source: RANG.into(), title: "Time is up".into(), body, icon: None, at: crate::os::now() };
            // The last one stays longer, for somebody who was away from the desk.
            self.whole.now = Some((toast, now + if more { AGAIN - Duration::from_millis(600) } else { AGAIN * 3 }));
        }
        self.settle();
        self.touch();
    }
    /// The end of the timer has been heard: no more ringing.
    pub fn hush_timer(&mut self) {
        self.planner.ring_at = None;
        if self.whole.now.as_ref().is_some_and(|n| n.0.source == RANG) {
            self.whole.now = None;
        }
        self.settle();
        self.touch();
    }
    /// A short word of our own, where notifications hang.
    pub fn say(&mut self, app: &str, source: &str, title: &str, body: &str, secs: u64) {
        let toast = Toast { id: 0, app: app.into(), source: source.into(), title: title.into(), body: body.into(), icon: None, at: crate::os::now() };
        self.whole.now = Some((toast, Instant::now() + Duration::from_secs(secs)));
        self.settle();
        self.touch();
    }

    pub fn start_timer(&mut self, secs: u32) {
        self.hush_timer();
        self.planner.timer = Some(Timer::start(secs, Instant::now()));
        (self.planner.set, self.planner.stop) = (secs.clamp(1, LONGEST), false);
        self.planner.typed.clear();
        self.settle();
    }
    pub fn start_stopwatch(&mut self) {
        self.planner.stop = true;
        if !self.planner.watch.running() {
            self.planner.watch.toggle(Instant::now());
        }
        self.settle();
    }
    /// Turn to a page beside the music.
    pub fn turn_page(&mut self, to: usize) {
        let to = to.min(TIMER);
        if to == self.planner.page {
            return;
        }
        (self.planner.was, self.planner.page) = (self.planner.page, to);
        self.planner.turn.set(0.0);
        self.planner.turn.go(1.0);
        self.planner.field = Field::default();
        self.planner.typed.clear();
        if to == TIMER && self.planner.timer.is_some_and(|t| t.done(Instant::now())) {
            self.planner.stop = false;
            self.hush_timer();
        }
        self.touch();
    }
    /// The home panel is opening or closing.
    pub fn planner_turn(&mut self, open: bool) {
        self.planner.field = Field::default();
        self.planner.typed.clear();
        self.planner.grab = None;
        self.planner.turn.set(1.0);
        let done = self.planner.timer.is_some_and(|t| t.done(Instant::now()));
        if open {
            if done {
                (self.planner.page, self.planner.stop) = (TIMER, false);
                self.planner.ring_at = None;
                if self.whole.now.as_ref().is_some_and(|n| n.0.source == RANG) {
                    self.whole.now = None;
                }
            }
        } else if done && (self.planner.page == TIMER && !self.planner.stop || self.planner.ring_at.is_none()) {
            // Seen, and now put away.
            (self.planner.timer, self.planner.ring_at) = (None, None);
        }
    }

    /// The list is read when it is first looked at or added to, and not before.
    pub fn want_list(&mut self) {
        if !std::mem::replace(&mut self.planner.wanted, true) {
            self.sys.read_list();
        }
    }
    pub fn add_task(&mut self, text: &str) -> bool {
        self.want_list();
        let Some(key) = self.planner.list.add(text) else { return false };
        self.planner.reflow();
        let at = self.planner.list.at(key).unwrap_or(0) as f32 * ROW;
        // So that what was just added is seen.
        let s = &mut self.planner.scroll;
        let top = s.goal;
        s.go(if at < top { at } else { top.max(at + ROW - VIEW) });
        self.list_changed();
        true
    }
    fn list_changed(&mut self) {
        self.planner.reflow();
        let most = self.planner.most_scroll();
        if self.planner.scroll.goal > most {
            self.planner.scroll.go(most);
        }
        self.save_list_soon();
        self.touch();
    }
    fn save_list_soon(&mut self) {
        (self.planner.changed, self.planner.save_at) = (true, Some(Instant::now() + WRITE_AFTER));
    }
    /// Written by a thread; never on a tour.
    pub fn write_list(&mut self) {
        if !self.discreet && self.planner.loaded {
            self.sys.write_list(self.planner.list.written());
        }
    }
    /// Before the end, once more and at once: a thread that is still writing would be ended half way.
    pub fn planner_close(&mut self) {
        if self.planner.changed && !self.discreet && self.planner.loaded {
            crate::sys::write_list_now(&self.planner.list.written());
        }
    }
    pub fn list_read(&mut self, text: Option<String>) {
        let Some(text) = text else {
            // Asked again the next time somebody looks.
            self.planner.wanted = false;
            return;
        };
        let early = !self.planner.list.tasks.is_empty();
        self.planner.list.take_over(List::read(&text));
        self.planner.loaded = true;
        if early {
            self.list_changed();
        }
        self.planner.reflow();
    }

    pub fn planner_act(&mut self, id: &Id) {
        let now = Instant::now();
        match id {
            Id::Rail(p) => self.turn_page(*p),
            Id::Tick => {
                let stop = self.planner.timer.is_none();
                if self.open != Some(Panel::Home) {
                    self.planner.page = TIMER;
                    self.show(Some(Panel::Home));
                }
                self.turn_page(TIMER);
                self.planner.stop = stop;
                self.hush_timer();
            }
            Id::Task(k) => {
                if self.planner.list.toggle(*k) {
                    self.planner.ticked = Some(*k);
                    self.list_changed();
                }
            }
            Id::TaskOff(k) => {
                if self.planner.list.remove(*k) {
                    self.list_changed();
                }
            }
            Id::ClearDone => {
                self.planner.list.clear_done();
                self.list_changed();
            }
            Id::NewTask => {
                let text = std::mem::take(&mut self.planner.field.text);
                self.planner.field = Field::default();
                if !text.trim().is_empty() {
                    self.add_task(&text);
                }
            }
            Id::Counting(stop) => {
                self.planner.stop = *stop;
                self.planner.typed.clear();
                if !*stop && self.planner.timer.is_some_and(|t| t.done(now)) {
                    self.hush_timer();
                }
                self.settle();
            }
            Id::Preset(secs) => {
                self.planner.set = *secs;
                self.planner.typed.clear();
            }
            Id::Minus => self.nudge(-1),
            Id::Plus => self.nudge(1),
            Id::Longer(secs) => {
                if let Some(t) = &mut self.planner.timer {
                    t.add(*secs, now);
                    self.hush_timer();
                }
            }
            Id::Primary => self.primary(),
            Id::Reset => {
                if self.planner.stop {
                    self.planner.watch.reset();
                } else {
                    self.planner.timer = None;
                    self.hush_timer();
                }
                self.settle();
            }
            Id::Lap => self.planner.watch.lap(now),
            _ => {}
        }
        self.touch();
    }
    /// Start, pause, go on, or that the end has been seen.
    fn primary(&mut self) {
        let now = Instant::now();
        if self.planner.stop {
            self.planner.watch.toggle(now);
        } else {
            match &mut self.planner.timer {
                Some(t) if t.done(now) => {
                    self.planner.timer = None;
                    self.hush_timer();
                }
                Some(t) if t.running() => t.pause(now),
                Some(t) => t.resume(now),
                None => return self.start_timer(self.planner.set),
            }
        }
        self.settle();
    }
    /// A minute more or less to start with.
    pub fn nudge(&mut self, by: i32) {
        if self.planner.timer.is_none() && !self.planner.stop {
            self.planner.typed.clear();
            let m = (self.planner.set / 60) as i32 + by;
            self.planner.set = m.clamp(1, (LONGEST / 60) as i32) as u32 * 60;
            self.touch();
        }
    }
    /// What the wheel does over the pages.
    pub fn planner_wheel(&mut self, part: f32, clicks: i32) {
        if self.planner.page == TODO {
            let to = (self.planner.scroll.goal - part * ROW * 2.0).clamp(0.0, self.planner.most_scroll());
            self.planner.scroll.go(to);
            self.touch();
        } else if self.planner.page == TIMER && clicks != 0 {
            self.nudge(clicks);
        }
    }

    pub fn planner_type(&mut self, c: char) {
        if self.open != Some(Panel::Home) || c.is_control() {
            return;
        }
        if self.planner.page == TODO {
            self.planner.field.insert(&c.to_string());
            self.touch();
        } else if self.planner.page == TIMER {
            if c == ' ' {
                self.primary();
            } else if c.is_ascii_digit() && !self.planner.stop && self.planner.timer.is_none() && self.planner.typed.len() < 3 {
                self.planner.typed.push(c);
                let m: u32 = self.planner.typed.parse().unwrap_or(0);
                if m == 0 {
                    self.planner.typed.clear();
                } else {
                    self.planner.set = m * 60;
                }
                self.touch();
            }
        }
    }
    pub fn planner_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        if k == VK_TAB {
            return self.turn_page((self.planner.page + if shift { 2 } else { 1 }) % 3);
        }
        match self.planner.page {
            MONTH => match k {
                VK_LEFT => self.turn_month(-1),
                VK_RIGHT => self.turn_month(1),
                VK_HOME => self.turn_month(-self.month),
                _ => {}
            },
            TODO => {
                let q = &mut self.planner.field;
                match k {
                    VK_RETURN => return self.planner_act(&Id::NewTask),
                    VK_LEFT => q.go(if ctrl { To::WordLeft } else { To::Left }, shift),
                    VK_RIGHT => q.go(if ctrl { To::WordRight } else { To::Right }, shift),
                    VK_HOME => q.go(To::Start, shift),
                    VK_END => q.go(To::End, shift),
                    VK_BACK | VK_DELETE => q.delete(match (k, ctrl) {
                        (VK_BACK, false) => To::Left,
                        (VK_BACK, true) => To::WordLeft,
                        (_, false) => To::Right,
                        (_, true) => To::WordRight,
                    }),
                    VK_A if ctrl => q.all(),
                    VK_V if ctrl => {
                        if let Some(t) = clip::read() {
                            q.insert(t.lines().next().unwrap_or_default());
                        }
                    }
                    VK_C if ctrl && !q.selected().is_empty() => {
                        clip::write(q.selected());
                    }
                    VK_UP => return self.planner_wheel(0.5, 0),
                    VK_DOWN => return self.planner_wheel(-0.5, 0),
                    _ => {}
                }
                self.touch();
            }
            _ => match k {
                VK_RETURN => self.primary(),
                VK_UP => self.nudge(1),
                VK_DOWN => self.nudge(-1),
                VK_LEFT => self.planner_act(&Id::Counting(false)),
                VK_RIGHT => self.planner_act(&Id::Counting(true)),
                VK_BACK => {
                    if self.planner.typed.pop().is_some() {
                        self.planner.set = self.planner.typed.parse::<u32>().unwrap_or(1).max(1) * 60;
                        self.touch();
                    }
                }
                _ => {}
            },
        }
    }

    /// The button went down on a line of the list.
    pub fn planner_press(&mut self, key: u32, y: f32, row: Rect) {
        self.planner.grab = Some(Grab { key, from: y, hold: y - row.y, pulled: false });
    }
    /// The button is held on a line: once it has gone far enough it comes along, and the others make room.
    pub fn planner_drag(&mut self, y: f32, top: f32) {
        let Some(g) = &mut self.planner.grab else { return };
        g.pulled |= (y - g.from).abs() > PULL;
        if !g.pulled {
            return;
        }
        let (key, hold) = (g.key, g.hold);
        // Past the edge of the list it goes on.
        let most = self.planner.most_scroll();
        let s = &mut self.planner.scroll;
        if y < top && s.goal > 0.0 {
            s.go((s.goal - ROW).max(0.0));
        } else if y > top + VIEW && s.goal < most {
            s.go((s.goal + ROW).min(most));
        }
        let at = (y - hold - top + self.planner.scroll.x).min((self.planner.list.tasks.len() as f32 - 1.0) * ROW).max(0.0);
        if self.planner.list.move_to(key, (at / ROW).round() as usize) {
            self.save_list_soon();
        }
        self.planner.reflow();
        if let Some(s) = self.planner.rows.get_mut(&key) {
            s.set(at);
        }
        self.touch();
    }
    /// The button came up. Says whether that was the end of a pull, and so no click.
    pub fn planner_drop(&mut self) -> bool {
        let pulled = self.planner.grab.take().is_some_and(|g| g.pulled);
        if pulled {
            self.planner.reflow();
            self.touch();
        }
        pulled
    }
}
