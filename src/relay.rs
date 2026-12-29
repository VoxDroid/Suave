//! While a new version takes the place of the old one, bar and dock stay in sight.
//!
//! The installer is the new version. It asks the one that runs where its parts are, lays a picture of what is there over them, says on it
//! that it is updating, and keeps the room at the edges. Under that the old one ends without giving anything back to Windows, and the new
//! one takes it over as it finds it. When the new one is there, the picture goes. Should the installer fall over in between, a helper that
//! only waits for its end gives everything back.
//!
//! An older version that knows nothing of this is asked in vain. Then only its bar is covered, as far as Windows says where that is.
use crate::base::beads::Sheet;
use crate::base::colour::Colour;
use crate::base::side::Side;
use crate::motion::{lerp, smooth};
use crate::os::{self, dress, edge, taskbar, Screen};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, OpenProcess, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The word with which the one that runs is asked for its parts, and told that somebody takes over.
pub const HAND_OVER: PCWSTR = w!("Suave.HandOver");
/// Tells the new one that it takes over: the name of what it says, once when it takes the room and once when it can be seen.
const ENV: &str = "SUAVE_RELAY";
/// Never longer than this, whatever happens underneath.
const MOST: Duration = Duration::from_secs(9);

/// A box on the screen, in pixels: where, how wide and how high.
pub type Area = (i32, i32, i32, i32);
/// What the one that runs says about itself.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Parts {
    pub bar: Option<Area>,
    /// The middle of the bar, where the time is.
    pub pill: Option<Area>,
    pub dock: Option<Area>,
    /// The frame along the other sides.
    pub more: Vec<Area>,
    /// The room it has at the edges: which side, and how many pixels.
    pub room: Vec<(Side, i32)>,
    pub body: Colour,
    pub text: Colour,
    pub accent: Colour,
    pub scale: f32,
}
impl Parts {
    fn words(&self) -> String {
        let mut out = String::new();
        for (name, area) in [("bar", self.bar), ("pill", self.pill), ("dock", self.dock)] {
            if let Some((x, y, w, h)) = area {
                out += &format!("{name} {x} {y} {w} {h}\n");
            }
        }
        for (x, y, w, h) in &self.more {
            out += &format!("edge {x} {y} {w} {h}\n");
        }
        for (side, px) in &self.room {
            out += &format!("room {} {px}\n", Side::ALL.iter().position(|s| s == side).unwrap_or(0));
        }
        for (name, c) in [("body", self.body), ("text", self.text), ("accent", self.accent)] {
            let [r, g, b] = [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            out += &format!("{name} {r} {g} {b}\n");
        }
        out + &format!("scale {}\n", (self.scale * 100.0).round() as i32)
    }
    /// Whatever makes no sense is left out.
    fn read(s: &str) -> Parts {
        let mut p = Parts { body: grey(0.11), text: grey(0.94), accent: Colour { r: 1.0, g: 0.70, b: 0.62, a: 1.0 }, scale: 1.0, ..Default::default() };
        for line in s.lines().take(40) {
            let mut all = line.split_whitespace();
            let name = all.next().unwrap_or_default();
            let n: Vec<i32> = all.map_while(|v| v.parse().ok()).collect();
            let area = || <[i32; 4]>::try_from(&n[..]).ok().map(|[x, y, w, h]| (x, y, w, h)).filter(|a| (1..=16_384).contains(&a.2) && (1..=16_384).contains(&a.3));
            let colour = || <[i32; 3]>::try_from(&n[..]).ok().map(|c| c.map(|v| v.clamp(0, 255) as f32 / 255.0)).map(|[r, g, b]| Colour { r, g, b, a: 1.0 });
            match name {
                "bar" => p.bar = area(),
                "pill" => p.pill = area(),
                "dock" => p.dock = area(),
                "edge" => p.more.extend(area()),
                "room" => {
                    if let [side @ 0..=3, px @ 1..=2000] = n[..] {
                        p.room.push((Side::ALL[side as usize], px));
                    }
                }
                "body" => p.body = colour().unwrap_or(p.body),
                "text" => p.text = colour().unwrap_or(p.text),
                "accent" => p.accent = colour().unwrap_or(p.accent),
                "scale" => p.scale = n.first().map_or(1.0, |v| (*v as f32 / 100.0).clamp(0.5, 5.0)),
                _ => {}
            }
        }
        p.room.truncate(4);
        p.more.truncate(7);
        p
    }
}
fn grey(v: f32) -> Colour {
    Colour { r: v, g: v, b: v, a: 1.0 }
}
fn file() -> PathBuf {
    os::home().join("handover")
}

// ---------------------------------------------------------------- the one that runs

/// The one that runs says where its parts are, and will leave without giving anything back. False if that cannot be written down: then
/// it leaves as always.
pub fn hand_over(p: &Parts) -> bool {
    std::fs::create_dir_all(os::home()).and_then(|_| std::fs::write(file(), p.words())).is_ok()
}
/// Is somebody taking over just now? Whoever cleans up leaves everything alone then.
pub fn under_way() -> bool {
    let age = std::fs::metadata(file()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    age.is_some_and(|a| a < Duration::from_secs(20))
}

// ---------------------------------------------------------------- the new one

/// What the new one has to say to whoever stands in for it.
pub struct Heir {
    name: String,
}
impl Heir {
    /// Asked once, at the start, before anything else is started from here.
    pub fn find() -> Option<Heir> {
        let name = std::env::var(ENV).ok()?;
        std::env::remove_var(ENV);
        name.starts_with("Local\\Suave.").then_some(Heir { name })
    }
    fn say(&self, what: &str) {
        unsafe {
            if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!("{}.{what}", self.name))) {
                let _ = SetEvent(e);
                let _ = CloseHandle(e);
            }
        }
    }
    /// It takes the room at the edges now.
    pub fn takes_room(&self) {
        self.say("room");
    }
    /// Should something hold it up, it is said to be seen anyway.
    pub fn later(&self) {
        let own = Heir { name: self.name.clone() };
        os::spawn("heir", move || {
            std::thread::sleep(Duration::from_millis(2500));
            own.seen();
        });
    }
    /// It can be seen, with all that belongs on it.
    pub fn seen(self) {
        self.say("seen");
    }
}

// ---------------------------------------------------------------- the installer

pub struct Relay {
    done: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
struct Events {
    room: HANDLE,
    seen: HANDLE,
}
unsafe impl Send for Events {}
impl Relay {
    /// Lay a picture over the one that runs, whose window for messages is `ears`. None where there is nothing to be seen.
    pub fn begin(ears: isize) -> Option<Relay> {
        let ears = HWND(ears as _);
        let _ = std::fs::remove_file(file());
        unsafe {
            let _ = PostMessageW(Some(ears), RegisterWindowMessageW(HAND_OVER), WPARAM(0), LPARAM(0));
        }
        let begun = Instant::now();
        let parts = loop {
            if let Some(s) = std::fs::read_to_string(file()).ok().filter(|s| s.contains("scale ")) {
                // An open panel closes meanwhile.
                std::thread::sleep(Duration::from_millis(450));
                break Parts::read(&s);
            }
            if begun.elapsed() > Duration::from_millis(700) {
                break guess()?;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let name = format!("Local\\Suave.relay.{}", std::process::id());
        let event = |what: &str| unsafe { CreateEventW(None, true, false, &HSTRING::from(format!("{name}.{what}"))) }.ok();
        let events = Events { room: event("room")?, seen: event("seen")? };
        // Should we fall over from here on, nobody would give anything back.
        let me = std::env::current_exe().ok()?;
        let mut old = 0;
        unsafe { GetWindowThreadProcessId(ears, Some(&mut old)) };
        taskbar::start(&me, &format!("--relay {} {old}", std::process::id()))?;
        std::env::set_var(ENV, &name);
        let done = Arc::new(AtomicBool::new(false));
        let (ready, up) = std::sync::mpsc::channel();
        let over = done.clone();
        let ears = ears.0 as isize;
        let thread = std::thread::Builder::new().name("relay".into()).spawn(move || stand_in(parts, ears, events, &over, &ready)).ok()?;
        // The old one is not ended before the picture is there.
        let _ = up.recv_timeout(Duration::from_millis(800));
        Some(Relay { done, thread: Some(thread) })
    }
    /// The new one runs: wait until it can be seen, and go.
    pub fn finish(mut self) {
        self.thread.take().map(std::thread::JoinHandle::join);
        std::env::remove_var(ENV);
        let _ = std::fs::remove_file(file());
    }
}
impl Drop for Relay {
    /// It did not work out: away with the picture at once.
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            self.done.store(true, SeqCst);
            let _ = t.join();
            std::env::remove_var(ENV);
            let _ = std::fs::remove_file(file());
        }
    }
}
/// An older one does not answer. Its bar is where the settings say, if windows leave just that much room there; nothing else is known of it.
fn guess() -> Option<Parts> {
    let s = os::screens().into_iter().next()?;
    let (x, y, w, h) = os::room(s.id)?;
    let prefs = crate::prefs::Prefs::load();
    let side = prefs.bar_side.side();
    let lacks = match side {
        Side::Top => y - s.y,
        Side::Bottom => s.y + s.h - y - h,
        Side::Left => x - s.x,
        Side::Right => s.x + s.w - x - w,
    };
    let px = ((prefs.bar_height + if prefs.bar_shape.floats() { 2.0 * prefs.frame } else { 0.0 }) * s.scale) as i32;
    if (lacks - px).abs() > 1 {
        return None;
    }
    let bar = strip(&s, side, px);
    let long = (170.0 * s.scale) as i32;
    let pill = if side.upright() { (bar.0, bar.1 + bar.3 / 2 - long / 2, bar.2, long) } else { (bar.0 + bar.2 / 2 - long / 2, bar.1, long, bar.3) };
    // At the bottom it gives the room to the taskbar before it goes. Ours would only come on top of that.
    let room = if side == Side::Bottom { vec![] } else { vec![(side, px)] };
    Some(Parts { bar: Some(bar), pill: Some(pill), room, scale: s.scale, ..Parts::read("") })
}
fn strip(s: &Screen, side: Side, px: i32) -> Area {
    match side {
        Side::Top => (s.x, s.y, s.w, px),
        Side::Bottom => (s.x, s.y + s.h - px, s.w, px),
        Side::Left => (s.x, s.y, px, s.h),
        Side::Right => (s.x + s.w - px, s.y, px, s.h),
    }
}

/// The life of the picture.
fn stand_in(p: Parts, ears: isize, events: Events, over: &AtomicBool, ready: &std::sync::mpsc::Sender<()>) {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // The bar last, for it says what is going on and nothing may lie over that.
    let areas = p.more.iter().copied().chain(p.dock).map(|a| (a, false)).chain(p.bar.map(|a| (a, true)));
    let mut all: Vec<(Picture, bool)> = areas.filter_map(|(a, words)| Some((Picture::of(a)?, words))).collect();
    let still = !os::wishes().motion;
    let begun = Instant::now();
    let (mut told, mut room, mut left, mut ending) = (false, vec![], false, None);
    loop {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        let t = begun.elapsed().as_secs_f32();
        let is = |e: HANDLE| unsafe { WaitForSingleObject(e, 0) } == WAIT_OBJECT_0;
        // The old one lets go of the room when it is gone. Windows takes a moment to act on that, and by then it is asked for again.
        if !left && !unsafe { IsWindow(Some(HWND(ears as _))) }.as_bool() {
            left = true;
            if let Some(s) = os::screens().into_iter().next() {
                room = p.room.iter().enumerate().map(|(n, (side, px))| edge::Edge::take(&s, *px, *side, if n == 0 { edge::Of::Bar } else { edge::Of::Dock })).collect();
            }
        }
        if is(events.room) {
            room.clear();
        }
        if ending.is_none() && (is(events.seen) || over.load(SeqCst) || begun.elapsed() > MOST) {
            ending = Some(Instant::now());
        }
        let away = ending.map_or(0.0, |e: Instant| if still { 1.0 } else { e.elapsed().as_secs_f32() / 0.28 });
        let t = if still { 1.0 } else { t };
        let seen = 1.0 - smooth(away);
        for (picture, words) in &mut all {
            picture.show(*words, &p, t, seen);
        }
        if !told {
            told = true;
            let _ = ready.send(());
        }
        if away >= 1.0 {
            break;
        }
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
    drop(room);
    edge::settle(Duration::from_millis(300));
    unsafe {
        let _ = CloseHandle(events.room);
        let _ = CloseHandle(events.seen);
    }
}
/// A piece of the screen as it was, in a window over it that nobody can touch.
struct Picture {
    window: HWND,
    at: Area,
    dc: HDC,
    bits: HBITMAP,
    px: *mut u32,
    was: Vec<u32>,
    shown: bool,
    sheet: Sheet,
}
impl Picture {
    fn of(at: Area) -> Option<Picture> {
        let (x, y, w, h) = at;
        unsafe {
            let me = GetModuleHandleW(None).ok()?;
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(quiet), hInstance: me.into(), lpszClassName: w!("Suave.Relay"), ..Default::default() });
            let how = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let window = CreateWindowExW(how, w!("Suave.Relay"), PCWSTR::null(), WS_POPUP, x, y, w, h, None, None, Some(me.into()), None).ok()?;
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = std::ptr::null_mut();
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bits = CreateDIBSection(None, &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut px, None, 0);
            let done = bits.as_ref().is_ok_and(|b| {
                SelectObject(dc, (*b).into());
                BitBlt(dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok()
            });
            ReleaseDC(None, screen);
            let (Ok(bits), true) = (bits, done) else {
                let _ = DeleteDC(dc);
                let _ = DestroyWindow(window);
                return None;
            };
            let _ = GdiFlush();
            let px = px as *mut u32;
            let was: Vec<u32> = std::slice::from_raw_parts(px, (w * h) as usize).iter().map(|p| p | 0xFF00_0000).collect();
            Some(Picture { window, at, dc, bits, px, was, shown: false, sheet: Sheet::default() })
        }
    }
    /// `words`: this is the bar, and what is going on is said in the middle of it.
    fn show(&mut self, words: bool, p: &Parts, t: f32, seen: f32) {
        let (w, h) = (self.at.2, self.at.3);
        let all = unsafe { std::slice::from_raw_parts_mut(self.px, (w * h) as usize) };
        if words || !self.shown {
            all.copy_from_slice(&self.was);
        }
        if let (true, Some(pill)) = (words, p.pill) {
            self.say(pill, p, t);
        }
        unsafe {
            let _ = GdiFlush();
            let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (seen * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
            let (to, size, from) = (POINT { x: self.at.0, y: self.at.1 }, SIZE { cx: w, cy: h }, POINT::default());
            let _ = UpdateLayeredWindow(self.window, None, Some(&to), Some(&size), Some(self.dc), Some(&from), COLORREF(0), Some(&how), ULW_ALPHA);
            if !self.shown {
                self.shown = true;
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
            // The new one opens its windows above all others as well, and is not to be seen before it is whole.
            let _ = SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING | SWP_NOOWNERZORDER);
        }
    }
    /// A capsule in the colour of the bar where the time was, three beads that light up in turn, and one word.
    fn say(&mut self, pill: Area, p: &Parts, t: f32) {
        let k = p.scale;
        let come = smooth(t / 0.22);
        let upright = pill.3 > pill.2;
        let (long, thick) = if upright { (pill.3, pill.2) } else { (pill.2, pill.3) };
        let worded = !upright && long as f32 >= 120.0 * k;
        // Points of the sheet lie over the pill.
        let (pw, ph) = (pill.2.min(self.at.2), pill.3.min(self.at.3));
        let (ox, oy) = ((pill.0 - self.at.0).clamp(0, self.at.2 - pw), (pill.1 - self.at.1).clamp(0, self.at.3 - ph));
        self.sheet.fresh(pw as usize, ph as usize, k);
        let (w, h) = (pw as f32 / k, ph as f32 / k);
        let deep = (thick as f32 / k - 6.0).clamp(16.0, 34.0);
        let half = if upright { (deep / 2.0, h / 2.0 - 2.0) } else { (w / 2.0 - 2.0, deep / 2.0) };
        self.sheet.fill((w / 2.0 - half.0, h / 2.0 - half.1), (w / 2.0 + half.0, h / 2.0 + half.1), deep / 2.0, p.body.alpha(come));
        const STEP: f32 = 13.0;
        // The word is about 58 wide.
        let first = if worded { w / 2.0 - 50.0 } else { -STEP };
        for i in 0..3 {
            // One after the other, like a breath that runs through them.
            let turn = ((t * 1.6 - i as f32 * 0.22).fract() * std::f32::consts::TAU).cos() * 0.5 + 0.5;
            let c = p.accent.mix(p.body, 0.62 * smooth(turn)).faint(come);
            let along = first + i as f32 * STEP;
            let at = match (worded, upright) {
                (true, _) => (along, h / 2.0),
                (_, true) => (w / 2.0, h / 2.0 + along),
                _ => (w / 2.0 + along, h / 2.0),
            };
            self.sheet.disc(at, lerp(4.2, 3.0, smooth(turn)), c);
        }
        let mut over = vec![0u32; (pw * ph) as usize];
        self.sheet.write(&mut over, None);
        let all = unsafe { std::slice::from_raw_parts_mut(self.px, (self.at.2 * self.at.3) as usize) };
        for (n, o) in over.iter().enumerate() {
            let a = o >> 24;
            if a > 0 {
                let to = &mut all[((oy + n as i32 / pw) * self.at.2 + ox + n as i32 % pw) as usize];
                let mix = |at: u32| ((o >> at & 255) + (*to >> at & 255) * (255 - a) / 255).min(255) << at;
                *to = 0xFF00_0000 | mix(0) | mix(8) | mix(16);
            }
        }
        if worded {
            let c = p.body.mix(p.text, come);
            let of = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
            unsafe {
                let font = CreateFontW(
                    -(13.0 * k).round() as i32,
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    ANTIALIASED_QUALITY,
                    0,
                    w!("Segoe UI Variable Text"),
                );
                let old = SelectObject(self.dc, font.into());
                SetBkMode(self.dc, TRANSPARENT);
                SetTextColor(self.dc, COLORREF(of(c.r) | of(c.g) << 8 | of(c.b) << 16));
                let left = ox + ((w / 2.0 - 50.0 + 2.0 * STEP + 13.0) * k) as i32;
                let mut r = RECT { left, top: oy, right: ox + pw, bottom: oy + ph };
                let mut s: Vec<u16> = "Updating".encode_utf16().collect();
                DrawTextW(self.dc, &mut s, &mut r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                let _ = GdiFlush();
                SelectObject(self.dc, old);
                let _ = DeleteObject(font.into());
            }
            // What draws text knows nothing of being opaque.
            for y in oy..oy + ph {
                all[(y * self.at.2 + ox) as usize..(y * self.at.2 + ox + pw) as usize].iter_mut().for_each(|p| *p |= 0xFF00_0000);
            }
        }
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bits.into());
        }
    }
}
unsafe extern "system" fn quiet(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

// ---------------------------------------------------------------- the helper

/// `--relay <installer> <old one>`: wait for the end of an installer. If nobody has taken over by then, Windows gets back what is its own.
pub fn helper(args: &[String], there: impl Fn() -> bool) {
    let Some(pid) = args.first().and_then(|a| a.parse::<u32>().ok()) else { return };
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            // Held from the start, or its number could be somebody else's by then.
            let old = args.get(1).and_then(|a| a.parse().ok()).and_then(|o| OpenProcess(PROCESS_SYNCHRONIZE, false, o).ok());
            WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
            if let Some(old) = old {
                // One that is just leaving is not one that takes over.
                WaitForSingleObject(old, 5000);
                let _ = CloseHandle(old);
            }
        }
    }
    let comes = || {
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(6) {
            if there() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        false
    };
    // The one that is installed is started once more. Only where there is none that starts does Windows get back what is its own.
    // Unless somebody is at it again, who sees to all of this.
    if comes() || crate::setup::at_work() || crate::setup::start_installed() && comes() {
        return;
    }
    crate::setup::stop_installed();
    let _ = std::fs::remove_file(file());
    os::toast::banners(true);
    os::snap::away(false);
    os::place::sweep(false);
    dress::sweep(false, Duration::from_secs(30));
    let _ = (0..5).any(|_| taskbar::restore());
}

/// `--relay-look <seconds> <x> <y> <w> <h>`: the picture over a piece of the screen, for looking at it.
#[cfg(feature = "tour")]
pub fn look(args: &[String]) {
    let n: Vec<i32> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let [long, x, y, w, h] = n[..] else { return };
    let event = || unsafe { CreateEventW(None, true, false, None) }.unwrap();
    let pill = if h > w { (x, y + h / 2 - 90, w, 180) } else { (x + w / 2 - 90, y, 180, h) };
    let p = Parts { bar: Some((x, y, w, h)), pill: Some(pill), ..Parts::read("body 28 18 16\ntext 244 234 232\naccent 255 179 159\nscale 100") };
    let over = Arc::new(AtomicBool::new(false));
    let end = over.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(long as u64));
        end.store(true, SeqCst);
    });
    // A window that stays: the room is left alone.
    let ours = unsafe { GetDesktopWindow() }.0 as isize;
    stand_in(p, ours, Events { room: event(), seen: event() }, &over, &std::sync::mpsc::channel().0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_handed_over_arrives() {
        let c = |r: u8, g: u8, b: u8| Colour { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 };
        let p = Parts {
            bar: Some((0, 0, 1920, 54)),
            pill: Some((-20, 4, 300, 44)),
            dock: None,
            more: vec![(0, 54, 44, 1000), (1876, 54, 44, 1000)],
            room: vec![(Side::Top, 54), (Side::Left, 90)],
            body: c(28, 18, 16),
            text: c(244, 234, 232),
            accent: c(255, 179, 159),
            scale: 1.25,
        };
        assert_eq!(Parts::read(&p.words()), p);
    }
    #[test]
    fn nonsense_is_left_out() {
        let p = Parts::read("bar 0 0 0 54\npill 1 2 3\ndock 5 5 99999 5\nroom 9 40\nroom 1 -4\nbody x y z\nscale 9000\nwhat 1 2 3 4\n\u{0}");
        assert_eq!((p.bar, p.pill, p.dock, p.room.len(), p.scale), (None, None, None, 0, 5.0));
        assert_eq!(Parts::read("").scale, 1.0);
    }
}
