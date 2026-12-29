//! The tiling of real windows, on a thread of its own: it waits for other programs now and then, and the one that draws the shell never may.
//! Which place belongs to whom is decided in `tile.rs`, and what is done to a window in `os/place.rs`; here is when.
//!
//! Windows tells of every window that comes, goes or is moved. After each of these all of them are looked at once, so nothing depends on
//! having heard everything, or in the right order.
#[cfg(feature = "tour")]
use crate::desk::shift::Shift;
use crate::desk::{self, shift::Move};
use crate::os::dress;
use crate::os::place::{self, answers, back, least, put, seen, there};
use crate::os::window::{self, every};
use crate::os::{self, hwnd, id};
use crate::tile::{beside, Id, Place, Room, Spiral, Way};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
#[cfg(feature = "tour")]
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoCreateInstance, CoIncrementMTAUsage, CLSCTX_ALL};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How it is wanted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wish {
    /// The air between two windows and around them, in units.
    pub gap: f32,
}

/// What the keys ask for, of the window in front.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Go(Way),
    Move(Way),
    Grow(Way),
    Float,
    Fill,
    Close,
}
/// Says that windows are about to go somewhere, and wants to hear when their pictures stand in their place. False: they jump.
type Show = Arc<dyn Fn(Vec<Move>, Sender<bool>) + Send + Sync>;

static ORDER: Mutex<(Option<Wish>, Vec<Do>)> = Mutex::new((None, vec![]));
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
/// The window of the thread that takes our messages; 0 while there is none.
static HOME: AtomicIsize = AtomicIsize::new(0);
const NEWS: u32 = WM_APP + 1;
const AGAIN: u32 = WM_APP + 2;

/// Windows tile like this from now on, or stand as they like again.
pub fn wear(wish: Option<Wish>, show: impl Fn(Vec<Move>, Sender<bool>) + Send + Sync + 'static) {
    let Some(wish) = wish else {
        // What an earlier run has left, though nobody wants it any more. Once will do.
        static TIDY: std::sync::Once = std::sync::Once::new();
        TIDY.call_once(|| crate::os::spawn("tidy", || place::sweep(false)));
        return off();
    };
    ORDER.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(wish);
    let mut worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if worker.as_ref().is_none_or(|w| w.is_finished()) {
        let show: Show = Arc::new(show);
        *worker = std::thread::Builder::new()
            .name("tiles".into())
            .stack_size(512 << 10)
            .spawn(move || live(wish, Some(show), || ORDER.lock().unwrap_or_else(|e| e.into_inner()).0.is_none()))
            .ok();
    } else {
        news();
    }
}
/// Everybody back to where they were. Waits for that, but not for ever.
pub fn off() {
    ORDER.lock().unwrap_or_else(|e| e.into_inner()).0 = None;
    let Some(worker) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let begun = Instant::now();
    while !worker.is_finished() && begun.elapsed() < Duration::from_millis(1500) {
        news();
        std::thread::sleep(Duration::from_millis(5));
    }
}
pub fn tell(what: Do) {
    ORDER.lock().unwrap_or_else(|e| e.into_inner()).1.push(what);
    news();
}
/// The room has changed, or may have: a bar, the dock, the screen.
pub fn again() {
    let h = HOME.load(SeqCst);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), AGAIN, WPARAM(0), LPARAM(0)) };
    }
}
fn news() {
    let h = HOME.load(SeqCst);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), NEWS, WPARAM(0), LPARAM(0)) };
    }
}

/// The screen whose windows tile: the main one.
fn screen() -> Option<os::Screen> {
    let all = os::screens();
    // Tried out, it can be another, where nobody works.
    let other = if cfg!(feature = "tour") { std::env::var("TILE_SCREEN").ok().and_then(|v| v.parse().ok()) } else { None };
    all.into_iter().nth(other.unwrap_or(0))
}
/// So many milliseconds after the last word of Windows everything is looked at: a program that opens says a lot at once.
const LULL: u32 = 12;
/// When windows go down or come up it is often all of them, one after the other.
const CROWD: u32 = 90;
/// And this much later once more, whether everybody stands where it was put.
const AFTER: u32 = 160;
const LOOK: usize = 1;
const CHECK: usize = 2;

/// The desktop of somebody who has only one, and whose Windows has no number for it.
const ONLY: u128 = 1;

struct Hall {
    wish: Wish,
    desks: HashMap<u128, Spiral>,
    manager: Option<IVirtualDesktopManager>,
    /// How the others stood around those that are away for a while, minimised for example: so they come back to their place.
    away: HashMap<Id, Spiral>,
    /// The least each can be: as it says, and as it has shown.
    least: HashMap<Id, (i32, i32)>,
    /// What each made of the last place it was given, where that is not what it is: it is not asked for the same again.
    took: HashMap<Id, (Place, Place)>,
    /// Those for whom there was no room.
    float: HashSet<Id>,
    /// Until then more may go down or come up.
    crowd: Instant,
    /// Somebody is pulling this one just now.
    held: Option<Id>,
    front: Option<Id>,
    /// What is seen while they go from one place to another. None: they just jump.
    show: Option<Show>,
    /// So often it has been tried to have them stand as they should.
    tries: u32,
    window: HWND,
}
thread_local! {
    static HALL: RefCell<Option<Hall>> = const { RefCell::new(None) };
}
/// Asking other programs, Windows may call us again in the middle of it. What that was about must not be lost: everything is looked at once
/// more when we are done.
fn with<T>(f: impl FnOnce(&mut Hall) -> T) -> Option<T> {
    HALL.with(|h| match h.try_borrow_mut() {
        Ok(mut h) => h.as_mut().map(f),
        Err(_) => {
            again();
            None
        }
    })
}

impl Hall {
    fn desk(&self, h: HWND) -> Option<u128> {
        unsafe { self.manager.as_ref()?.GetWindowDesktopId(h) }.ok().map(|g| g.to_u128()).filter(|g| *g != 0)
    }
    /// The windows that take part, from top to bottom: those on the main screen.
    fn here(&self) -> Vec<HWND> {
        let Some(main) = screen() else { return vec![] };
        let on = |h: &HWND| unsafe { MonitorFromWindow(*h, MONITOR_DEFAULTTONEAREST) }.0 as isize == main.id;
        every().into_iter().filter(|h| tested(*h) && there(*h) && on(h) && place::tiles(*h)).collect()
    }
    /// What bars leave of the main screen, less the air at its edge.
    fn room(&self) -> Option<Room> {
        let s = screen()?;
        let (x, y, w, h) = os::room(s.id)?;
        let gap = (self.wish.gap * s.scale).round() as i32;
        Some(Room { at: Place { x: x + gap, y: y + gap, w: w - 2 * gap, h: h - 2 * gap }, gap })
    }
    /// Who is there, who is new, who has gone: and everybody to their place.
    fn look(&mut self) {
        let Some(room) = self.room() else { return };
        let here = self.here();
        let mut now = None;
        let mut on: HashMap<Id, Option<u128>> = HashMap::new();
        for h in &here {
            let d = self.desk(*h);
            now = now.or(d);
            on.insert(id(*h), d);
        }
        // One that has only just opened belongs to no desktop yet: it is seen, so it is on the one that is.
        let now = now.or_else(desk::shown).or((!here.is_empty()).then_some(ONLY));
        let on: HashMap<Id, u128> = on.into_iter().filter_map(|(i, d)| Some((i, d.or(now)?))).collect();
        // Gone, minimised, or on another desktop by now.
        for (d, s) in &mut self.desks {
            let was = s.clone();
            for i in s.ids() {
                let there = match on.get(&i) {
                    Some(o) => o == d,
                    // Of a desktop that is not seen nothing can be said, as long as the window lives.
                    // One with a film over the whole screen comes back to its place.
                    None => unsafe { IsWindow(Some(hwnd(i))) }.as_bool() && (Some(*d) != now || window::fullscreen(i).is_some()),
                };
                if !there {
                    s.close(i);
                    self.away.insert(i, was.clone());
                }
            }
        }
        let lives = |i: &Id| unsafe { IsWindow(Some(hwnd(*i))) }.as_bool();
        self.float.retain(lives);
        self.away.retain(|i, _| lives(i));
        self.least.retain(|i, _| lives(i));
        self.took.retain(|i, _| lives(i));
        let Some(now) = now else { return };
        let mut grown = vec![];
        // New ones, the lowest first: the one in front is the last to come, as if they had been opened one after the other.
        for h in here.iter().rev() {
            let i = id(*h);
            if on.get(&i) == Some(&now) && !self.desks.entry(now).or_default().has(i) && !self.float.contains(&i) {
                self.least.entry(i).or_insert_with(|| least(*h));
                let front = self.front.filter(|f| *f != i);
                let all = &self.least;
                let need = |i: Id| all.get(&i).copied().unwrap_or((120, 120));
                let s = self.desks.entry(now).or_default();
                // Back to its place, if the others still stand as they did around it.
                let kept = self.away.remove(&i).map(|was| {
                    let ids = s.ids();
                    (was.only(|o| ids.contains(&o)), was.only(|o| o == i || ids.contains(&o)))
                });
                match kept {
                    Some((before, with)) if before == *s && with.has(i) && with.fits(room, &need) => *s = with,
                    _ if s.open(i, front, room, &need) => {}
                    _ => {
                        self.float.insert(i);
                        continue;
                    }
                }
                // One that opens as large as the screen would lie over all the others.
                if unsafe { IsZoomed(*h) }.as_bool() && place::fresh(*h) {
                    grown.push(i);
                }
                self.front = Some(i);
            }
        }
        self.tries = 0;
        for i in grown {
            if let Some(p) = self.places(now, room).into_iter().find(|p| p.0 == i) {
                put(hwnd(i), p.1);
            }
        }
        self.settle(now, room);
    }
    fn places(&self, desk: u128, room: Room) -> Vec<(Id, Place)> {
        let all = &self.least;
        self.desks.get(&desk).map(|s| s.lay(room, &|i| all.get(&i).copied().unwrap_or((120, 120))).0).unwrap_or_default()
    }
    fn settle(&mut self, desk: u128, room: Room) {
        let all = &self.least;
        let Some(s) = self.desks.get(&desk) else { return };
        let mut moves = vec![];
        for (i, p) in s.lay(room, &|i| all.get(&i).copied().unwrap_or((120, 120))).0 {
            let h = hwnd(i);
            // One that fills the screen does so because somebody wants it.
            let is = seen(h);
            let refused = self.took.get(&i) == Some(&(p, is));
            if self.held != Some(i) && !unsafe { IsZoomed(h) }.as_bool() && is != p && !refused && window::fullscreen(i).is_none() {
                moves.push((i, p));
            }
        }
        if let Some(show) = self.show.as_ref().filter(|_| !moves.is_empty()) {
            let to = |p: &Place| RECT { left: p.x, top: p.y, right: p.x + p.w, bottom: p.y + p.h };
            let (tx, rx) = channel();
            show(moves.iter().map(|(i, p)| Move { h: *i, to: to(p) }).collect(), tx);
            // It has to be on the screen before what is behind it changes. Whoever is too busy for it lets them jump.
            let _ = rx.recv_timeout(Duration::from_millis(90));
        }
        let mut moved = false;
        for (i, p) in moves {
            moved |= put(hwnd(i), p);
        }
        if moved {
            unsafe { SetTimer(Some(self.window), CHECK, AFTER, None) };
        }
    }
    fn need(&self) -> HashMap<Id, (i32, i32)> {
        self.least.clone()
    }
    /// The desktop that is seen, going by what stands on it.
    fn now(&self) -> Option<u128> {
        self.here().into_iter().find_map(|h| self.desk(h)).or_else(desk::shown).or(Some(ONLY))
    }
    fn obey(&mut self, what: Do) {
        let front = id(unsafe { GetForegroundWindow() });
        let (Some(room), Some(now)) = (self.room(), self.now()) else { return };
        let all = self.need();
        let need = |i: Id| all.get(&i).copied().unwrap_or((120, 120));
        let step = room.gap.max(8) * 4;
        let Some(s) = self.desks.get_mut(&now) else { return };
        let places = s.lay(room, &need).0;
        // With nothing of ours in front, an arrow goes to the one that was there last.
        let from = if s.has(front) { front } else { self.front.filter(|f| s.has(*f)).or(s.ids().first().copied()).unwrap_or(0) };
        match what {
            Do::Go(way) => {
                let to = if s.has(front) { beside(&places, front, way) } else { Some(from) };
                if let Some(to) = to.filter(|t| *t != 0) {
                    window::focus(to);
                }
            }
            Do::Move(way) => {
                if beside(&places, front, way).is_some_and(|to| s.swap(front, to, room, &need)) {
                    self.settle(now, room);
                }
            }
            Do::Grow(way) if s.has(front) => {
                s.grow(front, way, step, room, &need);
                self.settle(now, room);
            }
            Do::Grow(_) => {}
            Do::Float if s.has(front) => {
                s.close(front);
                self.float.insert(front);
                // In the middle and of a size that shows that it floats.
                let r = room.at;
                let (w, h) = ((r.w * 11 / 20).max(need(front).0).min(r.w), (r.h * 13 / 20).max(need(front).1).min(r.h));
                put(hwnd(front), Place { x: r.x + (r.w - w) / 2, y: r.y + (r.h - h) / 2, w, h });
                self.settle(now, room);
            }
            Do::Float => {
                if self.float.remove(&front) {
                    // It may have changed its mind about how small it can be.
                    self.least.remove(&front);
                    self.took.remove(&front);
                    self.look();
                }
            }
            Do::Fill if place::tiles(hwnd(front)) => {
                let _ = unsafe { ShowWindowAsync(hwnd(front), if IsZoomed(hwnd(front)).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }) };
                unsafe { SetTimer(Some(self.window), LOOK, AFTER, None) };
            }
            Do::Fill => {}
            Do::Close if dress::framed(hwnd(front)) => window::close(front),
            // The desktop, or a panel of ours.
            Do::Close => {}
        }
    }
    /// Somebody has let go of a window: it was pulled by its title onto another, or by its edge.
    fn dropped(&mut self, h: HWND) {
        let i = id(h);
        if unsafe { IsZoomed(h).as_bool() || IsWindowArranged(h).as_bool() } {
            // Dropped at an edge of the screen, where Windows gave it a place. It goes back to its own.
            return;
        }
        let (Some(room), Some(now)) = (self.room(), self.now()) else { return };
        let all = self.need();
        let need = |i: Id| all.get(&i).copied().unwrap_or((120, 120));
        let Some(s) = self.desks.get_mut(&now).filter(|s| s.has(i)) else { return };
        let (places, seams) = s.lay(room, &need);
        let Some(was) = places.iter().find(|p| p.0 == i).map(|p| p.1) else { return };
        let is = seen(h);
        if (is.w, is.h) == (was.w, was.h) {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let Some((on, at)) = places.into_iter().find(|t| t.0 != i && t.1.has(p.x, p.y)) else { return };
            // Near an edge it goes beside; in the middle the two change places.
            let (u, v) = ((p.x - at.x) as f32 / at.w as f32, (p.y - at.y) as f32 / at.h as f32);
            let near = [(u, Way::Left), (1.0 - u, Way::Right), (v, Way::Up), (1.0 - v, Way::Down)].into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
            let beside = near.is_some_and(|(far, way)| far < 0.27 && s.put(i, on, way, room, &need));
            if !beside {
                s.swap(i, on, room, &need);
            }
        } else {
            // Each edge that has moved takes its gap along.
            let edges = [(true, was.x, is.x, -room.gap), (true, was.x + was.w, is.x + is.w, 0), (false, was.y, is.y, -room.gap), (false, was.y + was.h, is.y + is.h, 0)];
            for (level, old, new, off) in edges.into_iter().filter(|e| e.1 != e.2) {
                let along = |p: &Place| if level { p.y < was.y + was.h && was.y < p.y + p.h } else { p.x < was.x + was.w && was.x < p.x + p.w };
                let seam = seams.iter().find(|s| s.level == level && (if level { s.at.x } else { s.at.y }) == old + off && along(&s.at));
                if let Some(seam) = seam {
                    s.pull(seam, new + off);
                }
            }
        }
    }
    /// Does everybody stand where it was put? One that is larger could not be smaller, whatever it has said, and that is known from now on.
    fn check(&mut self) {
        let Some(room) = self.room() else { return };
        self.tries += 1;
        let Some(now) = self.now() else { return };
        let all = self.least.clone();
        let places = self.desks.get(&now).map(|s| s.lay(room, &|i| all.get(&i).copied().unwrap_or((120, 120))).0).unwrap_or_default();
        let off: Vec<(Id, Place, Place)> = places
            .into_iter()
            .map(|(i, p)| (i, p, seen(hwnd(i))))
            .filter(|(i, p, is)| p != is && self.held != Some(*i) && !unsafe { IsZoomed(hwnd(*i)) }.as_bool() && window::fullscreen(*i).is_none())
            .collect();
        // Once more, quietly: a program that has just begun has other things to do, or puts itself where it stood the last time.
        if !off.is_empty() && (self.tries < 3 || off.iter().any(|o| !answers(hwnd(o.0))) && self.tries < 20) {
            off.iter().for_each(|(i, p, _)| _ = put(hwnd(*i), *p));
            unsafe { SetTimer(Some(self.window), CHECK, AFTER, None) };
            return;
        }
        let mut learnt = false;
        for (i, p, is) in off {
            self.took.insert(i, (p, is));
            let l = self.least.entry(i).or_insert((120, 120));
            let more = (if is.w > p.w { is.w } else { l.0 }, if is.h > p.h { is.h } else { l.1 });
            if more != *l && answers(hwnd(i)) {
                *l = more;
                learnt = true;
            }
        }
        if learnt && self.tries < 40 {
            // With what is known now there may be no room for all of them. The last one goes and floats.
            let all = self.least.clone();
            let need = |i: Id| all.get(&i).copied().unwrap_or((120, 120));
            if let Some(s) = self.desks.get_mut(&now) {
                while !s.fits(room, &need) && s.ids().len() > 1 {
                    let last = self.front.filter(|f| s.has(*f)).or_else(|| s.ids().last().copied());
                    let Some(last) = last else { break };
                    s.close(last);
                    self.float.insert(last);
                    back(hwnd(last));
                    self.front = s.ids().last().copied();
                }
            }
            self.settle(now, room);
        }
    }
}

unsafe extern "system" fn home(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            AGAIN => {
                SetTimer(Some(h), LOOK, AFTER, None);
                LRESULT(0)
            }
            NEWS => {
                let done = with(|a| {
                    let what = {
                        let mut o = ORDER.lock().unwrap_or_else(|e| e.into_inner());
                        (o.0, std::mem::take(&mut o.1))
                    };
                    if let Some(w) = what.0.filter(|w| *w != a.wish) {
                        a.wish = w;
                        a.look();
                    }
                    what.1.into_iter().for_each(|d| a.obey(d));
                });
                if done.is_none() {
                    let _ = PostMessageW(Some(h), NEWS, WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_TIMER => {
                let _ = KillTimer(Some(h), wp.0);
                with(|a| match wp.0 {
                    LOOK => a.look(),
                    CHECK => a.check(),
                    _ => {}
                });
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
unsafe extern "system" fn told(_: HWINEVENTHOOK, what: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    with(|a| {
        match what {
            EVENT_SYSTEM_FOREGROUND => {
                if a.desks.values().any(|s| s.has(id(h))) {
                    a.front = Some(id(h));
                }
            }
            EVENT_SYSTEM_MOVESIZESTART => a.held = Some(id(h)),
            EVENT_SYSTEM_MOVESIZEEND => {
                a.held = None;
                a.dropped(h);
            }
            _ => {}
        }
        let crowd = matches!(what, EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND);
        if crowd {
            a.crowd = Instant::now() + Duration::from_millis(CROWD as u64);
        }
        let left = a.crowd.saturating_duration_since(Instant::now()).as_millis() as u32;
        unsafe { SetTimer(Some(a.window), LOOK, LULL.max(left), None) };
    });
}

/// Tried out, only those are touched that were named.
#[cfg(feature = "tour")]
static NAMED: Mutex<Vec<isize>> = Mutex::new(vec![]);
#[cfg(feature = "tour")]
fn tested(h: HWND) -> bool {
    NAMED.lock().unwrap().contains(&id(h))
}
#[cfg(not(feature = "tour"))]
fn tested(_: HWND) -> bool {
    true
}

/// The life of the thread, until `over` says so.
fn live(wish: Wish, show: Option<Show>, over: impl Fn() -> bool) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(me) = windows::Win32::System::LibraryLoader::GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(home), hInstance: me.into(), lpszClassName: w!("Suave.Tiles"), ..Default::default() });
        let Ok(window) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Suave.Tiles"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None) else { return };
        // What one before us has moved goes on from where it is; it is ours to give back now.
        place::adopt();
        HOME.store(window.0 as isize, SeqCst);
        let _ = CoIncrementMTAUsage();
        let manager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok();
        let hall = Hall {
            wish,
            desks: HashMap::new(),
            manager,
            away: HashMap::new(),
            least: HashMap::new(),
            took: HashMap::new(),
            float: HashSet::new(),
            crowd: Instant::now(),
            held: None,
            front: None,
            show,
            tries: 0,
            window,
        };
        HALL.with(|h| *h.borrow_mut() = Some(hall));
        let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let ears = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(told), 0, 0, how));
        with(|a| a.look());
        let mut m = MSG::default();
        while !over() && GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        HOME.store(0, SeqCst);
        ears.into_iter().for_each(|e| _ = UnhookWinEvent(e));
        HALL.with(|h| h.borrow_mut().take());
        place::sweep(true);
        let _ = DestroyWindow(window);
    }
}

/// `--tile <seconds>`: tile the windows whose numbers come in, one on a line, and no others. For trying it out.
#[cfg(feature = "tour")]
pub fn trial(args: &[String]) {
    if args.first().is_some_and(|a| a == "sweep") {
        return place::sweep(false);
    }
    let long = args.first().and_then(|a| a.parse().ok()).unwrap_or(5.0);
    std::thread::spawn(|| {
        for l in std::io::stdin().lines().map_while(|l| l.ok()) {
            let way = |w: &str| [("left", Way::Left), ("right", Way::Right), ("up", Way::Up), ("down", Way::Down)].into_iter().find(|n| n.0 == w).map(|n| n.1);
            let order = match l.trim().split_once(' ') {
                Some(("go", w)) => way(w).map(Do::Go),
                Some(("move", w)) => way(w).map(Do::Move),
                Some(("grow", w)) => way(w).map(Do::Grow),
                Some(("do", "float")) => Some(Do::Float),
                Some(("do", "fill")) => Some(Do::Fill),
                Some(("do", "close")) => Some(Do::Close),
                _ => None,
            };
            if let Some(o) = order {
                tell(o);
            }
            let Ok(i) = l.trim().parse() else { continue };
            NAMED.lock().unwrap().push(i);
            let _ = unsafe { PostMessageW(FindWindowExW(Some(HWND_MESSAGE), None, w!("Suave.Tiles"), None).ok(), WM_TIMER, WPARAM(LOOK), LPARAM(0)) };
        }
    });
    let until = Instant::now() + Duration::from_secs_f32(long);
    println!("ready");
    let show: Option<Show> = (std::env::var_os("TILE_JUMP").is_none()).then(|| {
        let (tx, rx) = channel::<(Vec<Move>, Sender<bool>)>();
        std::thread::spawn(move || {
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            let Some(mut stage) = stage() else { return };
            let mut last = Instant::now();
            loop {
                let new = if stage.up() { rx.try_recv().ok() } else { rx.recv().ok() };
                if let Some((moves, up)) = new {
                    let done = stage.go(&moves, 0);
                    for _ in 0..2 {
                        let _ = unsafe { DwmFlush() };
                    }
                    let _ = up.send(done);
                    last = Instant::now();
                }
                let dt = last.elapsed().as_secs_f32().min(0.034);
                last = Instant::now();
                stage.step(dt);
                let _ = unsafe { DwmFlush() };
            }
        });
        let tx = Mutex::new(tx);
        Arc::new(move |moves, up| _ = tx.lock().unwrap().send((moves, up))) as Show
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(50));
        if Instant::now() >= until {
            news();
        }
    });
    live(Wish { gap: 10.0 }, show, move || Instant::now() >= until);
}
#[cfg(feature = "tour")]
fn gpu() -> Option<windows::Win32::Graphics::Direct3D11::ID3D11Device> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
    let mut gpu = None;
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut gpu), None, None) }.ok()?;
    gpu
}
#[cfg(feature = "tour")]
fn stage() -> Option<Shift> {
    let s = screen()?;
    Shift::new((s.x, s.y, s.w, s.h), s.scale, 19.0, &gpu()?).inspect_err(|e| println!("no stage: {e}")).ok()
}

/// `--fly <window> <x> <y>`: let this window fly there when it is minimised, for four seconds. For trying it out.
#[cfg(feature = "tour")]
pub fn fly(args: &[String]) {
    use crate::desk::fly::Fly;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    static WENT: AtomicIsize = AtomicIsize::new(0);
    unsafe extern "system" fn told(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
        WENT.store(id(h), SeqCst);
    }
    let n: Vec<isize> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let [h, x, y] = n[..] else { return };
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let on = windows::core::BOOL(1);
        println!("still: {:?}", DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4));
        let on = MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST).0 as isize;
        let s = os::screens().into_iter().find(|s| s.id == on).unwrap();
        let mut f = Fly::new((s.x, s.y, s.w, s.h), s.scale, &gpu().unwrap()).unwrap();
        let _ear = SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZESTART, None, Some(told), 0, 0, WINEVENT_OUTOFCONTEXT);
        let (mut at, mut all) = (RECT::default(), RECT::default());
        println!("ready");
        let (until, mut last, mut m) = (Instant::now() + Duration::from_secs(4), Instant::now(), MSG::default());
        while Instant::now() < until {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            if !IsIconic(hwnd(h)).as_bool() {
                let p = seen(hwnd(h));
                at = RECT { left: p.x, top: p.y, right: p.x + p.w, bottom: p.y + p.h };
                let _ = GetWindowRect(hwnd(h), &mut all);
            }
            if WENT.swap(0, SeqCst) == h {
                let (x, y) = (x as i32, y as i32);
                println!("{:?}", f.go(h, at, all, RECT { left: x, top: y, right: x + 44, bottom: y + 44 }, false, 8.0, 0));
                last = Instant::now();
            }
            let dt = last.elapsed().as_secs_f32().min(0.034);
            last = Instant::now();
            f.step(dt);
            let _ = DwmFlush();
        }
        let off = windows::core::BOOL(0);
        let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, 4);
    }
}
