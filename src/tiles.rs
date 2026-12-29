//! The tiling of real windows, on a thread of its own: it waits for other programs now and then, and the one that draws the shell never may.
//! Which place belongs to whom is decided in `tile.rs`, and what is done to a window in `os/place.rs`; here is when.
//!
//! Windows tells of every window that comes, goes or is moved. After each of these all of them are looked at once, so nothing depends on
//! having heard everything, or in the right order.
use crate::desk::shift::{Move, Shift};
use crate::os::place::{self, back, least, put, seen, there};
use crate::os::window::every;
use crate::os::{self, hwnd, id};
use crate::tile::{Id, Place, Room, Spiral};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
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

/// So many milliseconds after the last word of Windows everything is looked at: a program that opens says a lot at once.
const LULL: u32 = 12;
/// And this much later once more, whether everybody stands where it was put.
const AFTER: u32 = 160;
const LOOK: usize = 1;
const CHECK: usize = 2;

struct Hall {
    wish: Wish,
    desks: HashMap<u128, Spiral>,
    manager: Option<IVirtualDesktopManager>,
    /// The least each can be: as it says, and as it has shown.
    least: HashMap<Id, (i32, i32)>,
    /// Those for whom there was no room.
    float: HashSet<Id>,
    /// Somebody is pulling this one just now.
    held: Option<Id>,
    front: Option<Id>,
    /// What is seen while they go from one place to another. None: they just jump.
    stage: Option<Shift>,
    /// So often it has been tried to have them stand as they should.
    tries: u32,
    window: HWND,
}
thread_local! {
    static HALL: RefCell<Option<Hall>> = const { RefCell::new(None) };
}
fn with<T>(f: impl FnOnce(&mut Hall) -> T) -> Option<T> {
    HALL.with(|h| h.try_borrow_mut().ok().and_then(|mut h| h.as_mut().map(f)))
}

impl Hall {
    fn desk(&self, h: HWND) -> Option<u128> {
        unsafe { self.manager.as_ref()?.GetWindowDesktopId(h) }.ok().map(|g| g.to_u128()).filter(|g| *g != 0)
    }
    /// What bars leave of the main screen, less the air at its edge.
    fn room(&self) -> Option<Room> {
        let s = os::screens().into_iter().next()?;
        let (x, y, w, h) = os::room(s.id)?;
        let gap = (self.wish.gap * s.scale).round() as i32;
        Some(Room { at: Place { x: x + gap, y: y + gap, w: w - 2 * gap, h: h - 2 * gap }, gap })
    }
    /// Who is there, who is new, who has gone: and everybody to their place.
    fn look(&mut self) {
        let Some(room) = self.room() else { return };
        let here: Vec<HWND> = every().into_iter().filter(|h| tested(*h) && there(*h) && place::tiles(*h)).collect();
        let mut now = None;
        let mut on: HashMap<Id, u128> = HashMap::new();
        for h in &here {
            if let Some(d) = self.desk(*h) {
                now = now.or(Some(d));
                on.insert(id(*h), d);
            }
        }
        // Gone, minimised, or on another desktop by now.
        for (d, s) in &mut self.desks {
            for i in s.ids() {
                let there = match on.get(&i) {
                    Some(o) => o == d,
                    // Of a desktop that is not seen nothing can be said, as long as the window lives.
                    None => Some(*d) != now && unsafe { IsWindow(Some(hwnd(i))) }.as_bool(),
                };
                if !there {
                    s.close(i);
                }
            }
        }
        let lives = |i: &Id| unsafe { IsWindow(Some(hwnd(*i))) }.as_bool();
        self.float.retain(lives);
        self.least.retain(|i, _| lives(i));
        let Some(now) = now else { return };
        // New ones, the lowest first: the one in front is the last to come, as if they had been opened one after the other.
        for h in here.iter().rev() {
            let i = id(*h);
            if on.get(&i) == Some(&now) && !self.desks.entry(now).or_default().has(i) && !self.float.contains(&i) {
                self.least.entry(i).or_insert_with(|| least(*h));
                let front = self.front.filter(|f| *f != i);
                let all = &self.least;
                if !self.desks.entry(now).or_default().open(i, front, room, &|i| all.get(&i).copied().unwrap_or((120, 120))) {
                    self.float.insert(i);
                    continue;
                }
                self.front = Some(i);
            }
        }
        self.tries = 0;
        self.settle(now, room);
    }
    fn settle(&mut self, desk: u128, room: Room) {
        let all = &self.least;
        let Some(s) = self.desks.get(&desk) else { return };
        let mut moves = vec![];
        for (i, p) in s.lay(room, &|i| all.get(&i).copied().unwrap_or((120, 120))).0 {
            let h = hwnd(i);
            // One that fills the screen does so because somebody wants it.
            if self.held != Some(i) && !unsafe { IsZoomed(h) }.as_bool() && seen(h) != p {
                moves.push((i, p));
            }
        }
        if let Some(stage) = self.stage.as_mut().filter(|_| !moves.is_empty()) {
            let to = |p: &Place| RECT { left: p.x, top: p.y, right: p.x + p.w, bottom: p.y + p.h };
            let all: Vec<Move> = moves.iter().map(|(i, p)| Move { h: *i, to: to(p) }).collect();
            if stage.go(&all, 0) {
                // It has to be on the screen before what is behind it changes.
                for _ in 0..2 {
                    let _ = unsafe { DwmFlush() };
                }
            }
        }
        let mut moved = false;
        for (i, p) in moves {
            moved |= put(hwnd(i), p);
        }
        if moved {
            unsafe { SetTimer(Some(self.window), CHECK, AFTER, None) };
        }
    }
    /// Does everybody stand where it was put? One that is larger could not be smaller, whatever it has said, and that is known from now on.
    fn check(&mut self) {
        let Some(room) = self.room() else { return };
        self.tries += 1;
        let now = every().into_iter().find(|h| tested(*h) && there(*h) && place::tiles(*h)).and_then(|h| self.desk(h));
        let Some(now) = now else { return };
        let all = self.least.clone();
        let places = self.desks.get(&now).map(|s| s.lay(room, &|i| all.get(&i).copied().unwrap_or((120, 120))).0).unwrap_or_default();
        let mut learnt = false;
        for (i, p) in places {
            let is = seen(hwnd(i));
            let l = self.least.entry(i).or_insert((120, 120));
            let more = (if is.w > p.w { is.w } else { l.0 }, if is.h > p.h { is.h } else { l.1 });
            if more != *l && self.held != Some(i) && !unsafe { IsZoomed(hwnd(i)) }.as_bool() {
                *l = more;
                learnt = true;
            }
        }
        if learnt && self.tries < 4 {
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
            EVENT_SYSTEM_MOVESIZEEND => a.held = None,
            _ => {}
        }
        unsafe { SetTimer(Some(a.window), LOOK, LULL, None) };
    });
}

/// Tried out, only those are touched that were named.
#[cfg(feature = "tour")]
static NAMED: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(vec![]);
#[cfg(feature = "tour")]
fn tested(h: HWND) -> bool {
    NAMED.lock().unwrap().contains(&id(h))
}
#[cfg(not(feature = "tour"))]
fn tested(_: HWND) -> bool {
    true
}

/// The life of the thread, until `over` says so.
fn live(wish: Wish, stage: Option<Shift>, over: impl Fn() -> bool) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(me) = windows::Win32::System::LibraryLoader::GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(home), hInstance: me.into(), lpszClassName: w!("Suave.Tiles"), ..Default::default() });
        let Ok(window) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Suave.Tiles"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None) else { return };
        place::sweep(false);
        let _ = CoIncrementMTAUsage();
        let manager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok();
        let hall = Hall { wish, desks: HashMap::new(), manager, least: HashMap::new(), float: HashSet::new(), held: None, front: None, stage, tries: 0, window };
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
        SetTimer(Some(window), 3, 100, None);
        let (mut m, mut last) = (MSG::default(), Instant::now());
        while !over() {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
                SetTimer(Some(window), 3, 100, None);
            }
            let dt = last.elapsed().as_secs_f32().min(0.034);
            last = Instant::now();
            if with(|a| a.stage.as_mut().is_some_and(|s| s.step(dt))) == Some(true) {
                let _ = DwmFlush();
            } else {
                let _ = WaitMessage();
                last = Instant::now();
            }
        }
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
        for i in std::io::stdin().lines().map_while(|l| l.ok()).filter_map(|l| l.trim().parse().ok()) {
            NAMED.lock().unwrap().push(i);
            let _ = unsafe { PostMessageW(FindWindowExW(Some(HWND_MESSAGE), None, w!("Suave.Tiles"), None).ok(), WM_TIMER, WPARAM(LOOK), LPARAM(0)) };
        }
    });
    let until = Instant::now() + Duration::from_secs_f32(long);
    println!("ready");
    let stage = if std::env::var_os("TILE_JUMP").is_some() { None } else { stage() };
    live(Wish { gap: 10.0 }, stage, move || Instant::now() >= until);
}
#[cfg(feature = "tour")]
fn stage() -> Option<Shift> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
    let (s, mut gpu) = (os::screens().into_iter().next()?, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut gpu), None, None) }.ok()?;
    Shift::new((s.x, s.y, s.w, s.h), s.scale, 19.0, &gpu?).inspect_err(|e| println!("no stage: {e}")).ok()
}
