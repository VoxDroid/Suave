//! Beads in the place of the buttons of other programs' windows, on a thread of its own: it has to wait for those programs now and then,
//! and the one that draws the shell never may. It sleeps in between, and is not there at all while nobody has asked for it.
//!
//! A program that leaves its buttons to Windows is asked, from outside, to go without them, and a small window of ours with the beads
//! stands where they were. It is clear everywhere but on the beads, and what is clear lets the pointer through: so the title bar
//! around them is still that of the program, to be pulled, or pressed twice. A browser and many others paint their own and cannot be asked;
//! there the small window covers them, in the colour the strip has beside them.
use crate::base::beads::{Beads, Sheet, Skin, EDGE, STEP};
use crate::base::colour::Colour;
use crate::os::dress::{self, Round, BUTTONS, COLOURS, CORNERS, GLASS, LINE, NIGHT};
use crate::os::window::{class, cloaked, every, whose};
use crate::theme::oklch;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The strip of Explorer, with its tabs, is 40 high.
const TABS: f32 = 20.0;
/// How far one can be from a bead and still press it.
const TALL: f32 = 15.0;

/// What windows are to look like.
#[derive(Clone, PartialEq, Debug)]
pub struct Wish {
    /// Beads where Windows paints the buttons, and where a program does.
    pub beads: bool,
    pub painted: bool,
    /// How round the corners are; nothing leaves them to Windows.
    pub corners: Option<Round>,
    /// The line around a window in our colours, also where there are no beads.
    pub line: bool,
    /// Title bars as Suave is: of glass, or else in its colour where Windows paints them.
    pub titles: Titles,
    pub skin: Skin,
    /// The same for a strip that is light while ours is dark, or the other way round.
    pub other: Skin,
    pub dark: bool,
    /// Without animations.
    pub still: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Titles {
    Windows,
    Colour,
    Glass,
}
impl Wish {
    fn anything(&self) -> bool {
        self.beads || self.painted || self.corners.is_some() || self.line || self.titles != Titles::Windows
    }
}
/// The colours of a window in Suave's hue. `strength` as for the theme.
pub fn skin(dark: bool, hue: f32, strength: f32) -> Skin {
    let o = |l: f32, c: f32| oklch(l, c * strength, hue);
    if dark {
        Skin {
            lit: o(0.255, 0.016),
            low: o(0.215, 0.013),
            chip: o(0.325, 0.022),
            ink: o(0.95, 0.008),
            soft: o(0.74, 0.014),
            accent: o(0.84, 0.10),
            on_accent: o(0.26, 0.065),
            shut: oklch(0.66, 0.175, 27.0),
        }
    } else {
        Skin {
            lit: o(0.915, 0.012),
            low: o(0.945, 0.007),
            chip: o(0.86, 0.02),
            ink: o(0.22, 0.014),
            soft: o(0.44, 0.018),
            accent: o(0.52, 0.125),
            on_accent: o(0.99, 0.005),
            shut: oklch(0.60, 0.19, 27.0),
        }
    }
}

// ---------------------------------------------------------------- from outside

static ORDER: Mutex<Option<Wish>> = Mutex::new(None);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
/// The window of the thread that takes our messages; 0 while there is none.
static HOME: AtomicIsize = AtomicIsize::new(0);
/// It has made up its mind to end, and hears nothing any more.
static ENDS: AtomicBool = AtomicBool::new(false);
const NEWS: u32 = WM_APP + 1;
const LATER: u32 = WM_APP + 2;

/// Windows are to look like this from now on.
pub fn wear(w: Wish) {
    let mut worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if ENDS.load(SeqCst) {
        worker.take().map(JoinHandle::join);
    }
    if worker.is_none() && !w.anything() {
        // What an earlier run could not give back, though nobody wants anything any more. Once will do.
        static TIDY: std::sync::Once = std::sync::Once::new();
        TIDY.call_once(|| crate::os::spawn("tidy", || _ = dress::sweep(false, Duration::from_secs(5))));
        return;
    }
    *ORDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
    if worker.is_none() {
        ENDS.store(false, SeqCst);
        *worker = std::thread::Builder::new().name("beads".into()).stack_size(512 << 10).spawn(live).ok();
    } else {
        post(NEWS);
    }
}
/// Everything as it was, and the thread gone. Waits for that, but not for ever: it may be the last thing we do. What a window that hangs
/// keeps is given back by the guard, or the next time.
pub fn off() {
    let worker = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(worker) = worker else { return };
    *ORDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let begun = Instant::now();
    while !worker.is_finished() && begun.elapsed() < Duration::from_millis(1500) {
        // Asked again, for it may only just have been born.
        post(NEWS);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn post(what: u32) {
    let h = HOME.load(SeqCst);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), what, WPARAM(0), LPARAM(0)) };
    }
}

// ---------------------------------------------------------------- whose windows

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Explorer paints its strip and keeps a place in it for the buttons of Windows.
    Explorer,
    /// Any other program that leaves its buttons to Windows.
    Windows,
    /// It paints its own, and says where they are: painted, and many others.
    Painted,
    /// Only its corners, its line and its title bar.
    Bare,
}

fn owned(h: HWND) -> bool {
    unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid())
}
/// What a window is to us, if anything.
fn kind(h: HWND, w: &Wish) -> Option<Kind> {
    if !dress::framed(h) {
        return None;
    }
    let bare = (w.corners.is_some() || w.line || w.titles != Titles::Windows).then_some(Kind::Bare);
    let full = (WS_MAXIMIZEBOX | WS_MINIMIZEBOX).0;
    // Menus, bubbles and dialogs share their class with the windows of a program, but have an owner or fewer buttons.
    if dress::style(h) & full != full || owned(h) {
        return bare;
    }
    let what = match class(h).as_str() {
        "CabinetWClass" => w.beads.then_some(Kind::Explorer),
        _ if by_windows(h) => w.beads.then_some(Kind::Windows),
        // Whoever has none at all does not say that there are some.
        _ => (w.painted && dress::style(h) & WS_SYSMENU.0 != 0 && !matches!(ask(h, &bounds(h), scale(h)), Some(None))).then_some(Kind::Painted),
    };
    what.or(bare)
}
/// Has this window its buttons from Windows? Either Windows paints its whole title bar, which lies above what is the program's own, or
/// the program paints the bar and keeps a place in it for them, as Explorer does; then it has a small window for that.
fn by_windows(h: HWND) -> bool {
    let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    if ex & WS_EX_LAYOUTRTL.0 != 0 {
        return false;
    }
    // What has no buttons of its own accord gets none from us, unless it is us who took them.
    if dress::style(h) & WS_SYSMENU.0 == 0 && dress::marked(h).1 & BUTTONS == 0 {
        return false;
    }
    // Of one that is minimised nobody can say how high its bar is; whoever has gone without its buttons before had some.
    dress::marked(h).1 & BUTTONS != 0
        || caption(h).is_some()
        || unsafe { FindWindowExW(Some(h), None, w!("TITLE_BAR_SCAFFOLDING_WINDOW_CLASS"), None) }.is_ok_and(|c| !c.is_invalid())
}
/// Is this window still what it was when it was dressed? One that fills the screen for a film has no frame for a while: it keeps the mark
/// and gets its beads back when it is over, for its program writes back the style it had, and that is one without buttons.
fn stays(c: &Cover, w: &Wish) -> bool {
    let wanted = match c.kind {
        Kind::Explorer | Kind::Windows => w.beads,
        Kind::Painted => w.painted,
        Kind::Bare => false,
    };
    wanted && (c.kind == Kind::Painted || !dress::framed(c.of)) || kind(c.of, w) == Some(c.kind)
}
/// How large things are on the screen a window is on. The window itself may not know: it can be from before there were such screens.
fn scale(h: HWND) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x.max(96) as f32 / 96.0
}
/// Where a window is seen: without the wide edge by which it is sized.
fn bounds(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32) };
    r
}
/// How high the title bar is that Windows paints, in pixels, if it paints one.
fn caption(h: HWND) -> Option<i32> {
    unsafe {
        let (r, mut p, dpi) = (bounds(h), POINT::default(), (scale(h) * 96.0) as i32);
        let _ = ClientToScreen(h, &mut p);
        // A menu below it is not part of it.
        let most = GetSystemMetricsForDpi(SM_CYCAPTION, dpi as u32) + 8 * dpi / 96;
        (!IsIconic(h).as_bool() && p.y - r.top >= 20 * dpi / 96).then_some((p.y - r.top).min(most))
    }
}
/// Where the buttons of a window are, in pixels from its upper right corner as one sees it: the first and the last of a row and a column.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    right: i32,
    left: i32,
    top: i32,
    bottom: i32,
}
/// Such a program is asked what is where, as Windows asks it when the pointer moves. So it is right whatever its size, and wherever it has
/// none. The outer None: it does not answer in time.
fn ask(h: HWND, r: &RECT, k: f32) -> Option<Option<Place>> {
    let at = |x: i32, y: i32| {
        let mut said = 0usize;
        let l = ((r.top + y) as u16 as isize) << 16 | (r.right - 1 - x) as u16 as isize;
        let ok = unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), LPARAM(l), SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, Some(&mut said)) };
        (ok.0 != 0).then_some(said as u32)
    };
    let px = |v: f32| (v * k).round() as i32;
    let (y, close) = (px(15.0), px(20.0));
    if at(close, y)? != HTCLOSE || at(px(65.0), y)? != HTMAXBUTTON || at(px(110.0), y)? != HTMINBUTTON {
        return Some(None);
    }
    let slow = Cell::new(false);
    let at = |x: i32, y: i32| {
        // Once too slow is enough: the rest of the questions would hold up everybody else.
        let said = if slow.get() { None } else { at(x, y) };
        said.unwrap_or_else(|| {
            slow.set(true);
            0
        })
    };
    let p = Place {
        right: last(close, -1, |x| at(x, y) == HTCLOSE),
        left: last(px(110.0), px(200.0), |x| at(x, y) == HTMINBUTTON),
        top: last(y, -1, |y| at(close, y) == HTCLOSE),
        bottom: last(y, px(60.0), |y| at(close, y) == HTCLOSE),
    };
    (!slow.get()).then_some(Some(p))
}
/// The last place, between one that is right and one far away, that is still right.
fn last(mut on: i32, mut off: i32, right: impl Fn(i32) -> bool) -> i32 {
    while (on - off).abs() > 1 {
        let m = (on + off) / 2;
        if right(m) {
            on = m
        } else {
            off = m
        }
    }
    on
}
/// The window has a dialog open and takes nothing until that is answered. As Windows does, the dialog is brought forward.
fn waits(h: HWND) -> bool {
    unsafe {
        let waits = !IsWindowEnabled(h).as_bool();
        if waits {
            let _ = SetForegroundWindow(GetLastActivePopup(h));
        }
        waits
    }
}
/// A bubble or a menu of such a program takes the keyboard, and its window is still painted as the one in front.
fn leads(of: HWND, kind: Kind, front: HWND) -> bool {
    of == front || kind == Kind::Painted && class(front) == class(of) && unsafe { GetAncestor(front, GA_ROOTOWNER) } == of
}
fn word(c: Colour) -> u32 {
    let of = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    of(c.r) | of(c.g) << 8 | of(c.b) << 16
}

// ---------------------------------------------------------------- one window

/// One window of somebody, and the small one of ours that stands on it.
struct Cover {
    of: HWND,
    kind: Kind,
    /// Nothing for a window that only has other corners and another line.
    window: Option<HWND>,
    b: Beads,
    shown: bool,
    fresh: bool,
    size: (i32, i32),
    scale: f32,
    /// Where the beads stand in ours, and how far ours is from the upper right corner of its window.
    at: [(f32, f32); 3],
    inset: (f32, f32),
    down: Option<usize>,
    /// A press beside the beads, on a patch: when and where.
    pressed: Option<(Instant, POINT)>,
    /// Where a program has its own, whether that was asked of it maximised, and at which scale.
    place: Option<(Place, bool, f32)>,
    /// The colour of its strip, behind and in front, and how often it is still looked at.
    strip: [Option<Colour>; 2],
    looks: u32,
    patience: u32,
    last: Option<Instant>,
    /// Whether what the beads stand on is dark, and whether it is glass.
    dark: bool,
    glass: bool,
}
impl Cover {
    fn new(of: HWND, kind: Kind) -> Result<Cover> {
        let window = if kind == Kind::Bare { None } else { Some(small()?) };
        Ok(Cover {
            of,
            kind,
            window,
            b: Beads::new(0.0),
            shown: false,
            fresh: false,
            size: (0, 0),
            scale: 1.0,
            at: [(0.0, 0.0); 3],
            inset: (0.0, 0.0),
            down: None,
            pressed: None,
            place: None,
            strip: [None; 2],
            looks: 0,
            patience: 0,
            last: None,
            dark: true,
            glass: false,
        })
    }
    fn front(&self) -> bool {
        self.b.front.goal > 0.5
    }
    /// What is asked of Windows for this window: the line around it, its corners, and the colours of a title bar that Windows paints.
    fn dye(&mut self, w: &Wish) {
        let (t, front) = (&w.skin, self.front());
        if w.line {
            dress::line(self.of, word(if front { t.lit.mix(t.accent, 0.62) } else { t.chip }));
        }
        if let Some(r) = w.corners {
            dress::corners(self.of, r);
        }
        let words = word(if front { t.ink.mix(t.soft, 0.3) } else { t.soft.mix(t.low, 0.4) });
        let clear = word(if front { t.ink } else { t.ink.mix(t.soft, 0.75) });
        // Who paints the buttons paints all of the bar, and nothing of ours would be seen under it.
        let asked = if self.kind == Kind::Painted { Titles::Windows } else { w.titles };
        let painted = caption(self.of).is_some();
        (self.dark, self.glass) = (if painted && asked != Titles::Windows { w.dark } else { dress::dark(self.of) }, false);
        match (asked, painted) {
            (Titles::Glass, true) => {
                dress::glass(self.of, Some(w.dark));
                dress::words(self.of, clear);
                self.glass = true;
            }
            (Titles::Glass, false) if class(self.of) == "CabinetWClass" => {
                dress::glass(self.of, None);
                self.glass = true;
            }
            (Titles::Colour, true) => dress::paint(self.of, word(if front { t.lit } else { t.low }), words),
            _ => {}
        }
    }
    fn hide(&mut self) {
        if let (true, Some(h)) = (self.shown, self.window) {
            self.shown = false;
            self.b.seen.set(0.0);
            let _ = unsafe { ShowWindow(h, SW_HIDE) };
        }
    }
    /// Stand where the buttons of its window would be, just above it and below everything that is above it.
    fn follow(&mut self) {
        self.follow_from(self.place);
    }
    /// `was`: where its own buttons were the last time. Asked again, it may be the same.
    fn follow_from(&mut self, was: Option<(Place, bool, f32)>) {
        let Some(window) = self.window else { return };
        unsafe {
            let (of, r) = (self.of, bounds(self.of));
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(of, MONITOR_DEFAULTTONEAREST), &mut m);
            let (full, k) = (IsZoomed(of).as_bool(), scale(of));
            // A film or a game over the whole screen has no title bar. A maximised window stops at the bar, if there is one.
            let film = r == m.rcMonitor && m.rcMonitor != m.rcWork || dress::style(of) & WS_CAPTION.0 != WS_CAPTION.0;
            let gone = !IsWindowVisible(of).as_bool() || IsIconic(of).as_bool() || cloaked(of) || film;
            if self.kind == Kind::Painted && !gone && self.place.is_none_or(|p| (p.1, p.2) != (full, k)) {
                // Too busy to answer: where they were will do, if nothing else has changed.
                self.place = match ask(of, &r, k) {
                    Some(p) => p.map(|p| (p, full, k)),
                    None => was.filter(|p| (p.1, p.2) == (full, k)),
                };
                if self.place != was {
                    self.look();
                }
            }
            // Without its colour the beads would stand on a patch. Until it is known, it keeps its own.
            if gone || self.kind == Kind::Painted && (self.place.is_none() || self.strip().is_none()) {
                return self.hide();
            }
            if self.kind != Kind::Painted {
                dress::bare(of);
            }
            let px = |v: f32| (v * k).round() as i32;
            // The edge by which it is sized stays free; in a corner of the screen the beads reach into it.
            let (right, top, w, h, middle) = match self.place {
                Some((p, ..)) => (p.right, p.top, p.left + 1 - p.right, p.bottom + 1 - p.top, (p.bottom + 1) as f32 / 2.0 / k),
                None => {
                    let middle = if self.kind == Kind::Explorer { TABS } else { self.middle(k) };
                    let (right, top) = if full { (0, 0) } else { (px(8.0), px((middle - TALL).clamp(1.0, 6.0))) };
                    (right, top, px(EDGE + 2.5 * STEP) - right, px(middle + TALL) - top, middle)
                }
            };
            self.inset = (right as f32 / k, top as f32 / k);
            if (w, h) != self.size || k != self.scale {
                (self.size, self.scale, self.fresh) = ((w, h), k, true);
            }
            for i in 0..3 {
                self.at[i] = ((w + right) as f32 / k - EDGE - (2 - i) as f32 * STEP, middle - top as f32 / k);
            }
            if !self.shown || (self.b.full.goal > 0.5) != full {
                // Windows lets the window grow for a moment; the beads come when it is where it goes.
                self.b.seen.set(0.0);
                self.b.seen.go(1.0);
                self.b.full.set(full as u8 as f32);
                self.fresh = true;
            }
            let above = GetWindow(of, GW_HWNDPREV).ok();
            let keep = if above == Some(window) { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) };
            // One that is pinned above all others wants beads that are pinned as well.
            let first = if GetWindowLongPtrW(of, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 { HWND_TOPMOST } else { HWND_TOP };
            let how = SWP_NOACTIVATE | SWP_NOREDRAW | SWP_SHOWWINDOW | SWP_NOOWNERZORDER | keep;
            let _ = SetWindowPos(window, above.or(Some(first)), r.right - right - w, r.top + top, w, h, how);
            self.shown = true;
        }
    }
    /// The middle of the title bar, as Windows says where its buttons were.
    fn middle(&self, k: f32) -> f32 {
        let mut b = RECT::default();
        let said = unsafe { DwmGetWindowAttribute(self.of, DWMWA_CAPTION_BUTTON_BOUNDS, &mut b as *mut _ as _, size_of::<RECT>() as u32) }.is_ok();
        let high = caption(self.of).unwrap_or(if said && b.bottom > b.top { b.bottom } else { 0 });
        (high as f32 / k / 2.0).clamp(11.5, 28.0)
    }
    fn strip(&self) -> Option<Colour> {
        let f = self.front() as usize;
        self.strip[f].or(self.strip[1 - f])
    }
    /// Look at the strip of a program a few times from now on: it takes a moment to show what has changed.
    fn look(&mut self) {
        if let (Kind::Painted, Some(h)) = (self.kind, self.window) {
            (self.looks, self.patience) = (6, 20);
            unsafe { SetTimer(Some(h), 1, 70, None) };
        }
    }
    fn looked(&mut self) {
        self.looks = self.looks.saturating_sub(1);
        if self.looks == 0 {
            // Its strip may have been arranged anew, with the tabs at the side for example. Asked once, when it has come to rest.
            let was = self.place.take();
            let looks = std::mem::replace(&mut self.looks, 0);
            self.follow_from(was);
            self.looks = looks;
        }
        let seen = self.beside();
        if self.looks == 0 {
            // Something of ours or of others may lie over it just now: then a while longer, and more slowly.
            self.patience = if seen.is_some() || !self.shown && self.place.is_none() { 0 } else { self.patience.saturating_sub(1) };
            unsafe {
                if self.patience > 0 {
                    SetTimer(self.window, 1, 1000, None);
                } else {
                    let _ = KillTimer(self.window, 1);
                }
            }
        }
        if let Some(c) = seen {
            let f = self.front() as usize;
            if self.strip[f] != Some(c) {
                (self.strip[f], self.fresh) = (Some(c), true);
            }
            if !self.shown {
                self.follow();
            }
        }
    }
    /// The colour of the strip just beside the buttons, low down, where nothing else is painted. None while another window is over it.
    fn beside(&self) -> Option<Colour> {
        let (p, ..) = self.place?;
        let r = bounds(self.of);
        let at = POINT { x: r.right - 1 - p.left - 2, y: r.top + p.bottom - 1 };
        unsafe {
            if !IsWindowVisible(self.of).as_bool() || IsIconic(self.of).as_bool() || GetAncestor(WindowFromPoint(at), GA_ROOT) != self.of {
                return None;
            }
            let screen = GetDC(None);
            let c = GetPixel(screen, at.x, at.y).0;
            ReleaseDC(None, screen);
            let of = |n: u32| (c >> n & 255) as f32 / 255.0;
            (c != u32::MAX).then(|| Colour { r: of(0), g: of(8), b: of(16), a: 1.0 })
        }
    }
    /// The place of ours in which a bead can be pressed, in points. In a corner of the screen it reaches into it.
    fn touch(&self) -> (f32, f32, f32, f32) {
        let (w, h) = (self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale);
        ((self.at[0].0 - STEP / 2.0).max(0.0), 0.0, w, h)
    }
    fn under(&self, x: f32, y: f32) -> Option<usize> {
        let (l, t, r, b) = self.touch();
        ((l..r).contains(&x) && (t..b).contains(&y)).then(|| (0..2).find(|i| x < self.at[*i].0 + STEP / 2.0).unwrap_or(2))
    }
    /// The pointer is here, or gone.
    fn aim(&mut self, at: Option<(f32, f32)>) -> Option<usize> {
        let on = at.and_then(|(x, y)| self.under(x, y));
        self.b.aim(on.is_some(), on, self.down);
        on
    }
    /// Paint what has changed. Says whether there is more to come.
    fn frame(&mut self, w: &Wish, paper: &mut Paper) -> bool {
        let Some(h) = self.window.filter(|_| self.shown) else { return false };
        if !self.fresh && !self.b.moving() {
            self.last = None;
            return false;
        }
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 180.0, |l| (now - l).as_secs_f32().min(0.034));
        self.fresh = false;
        if w.still {
            self.b.arrive();
        } else {
            self.b.step(dt);
        }
        let (size, k) = (self.size, self.scale);
        paper.sheet.fresh(size.0.max(0) as usize, size.1.max(0) as usize, k);
        let mut t = if self.dark == w.dark { w.skin } else { w.other };
        if self.glass {
            // Whatever is behind it, a bead at rest lets it through as well.
            t.chip = t.ink.alpha(0.30);
        }
        if let Some(c) = self.strip().filter(|_| self.kind == Kind::Painted) {
            // Its corner is round and has a line around it, and both are left to be seen.
            let (e, q) = if self.b.full.goal > 0.5 { (0.0, 0.0) } else { (1.0, 7.0) };
            let (wide, high) = (size.0 as f32 / k, size.1 as f32 / k);
            paper.sheet.fill((-20.0, e - self.inset.1), (wide + self.inset.0 - e, high + 20.0), q, c.faint(crate::motion::smooth(self.b.seen.x)));
            // Beads that suit the strip they stand on: on a light one they are those of a light window.
            t = if (c.luminance() < 0.3) == w.dark { w.skin } else { w.other }.on(c);
        }
        self.b.paint(&mut paper.sheet, &t, &self.at, 2.0 * (self.at[0].1 + self.inset.1));
        let (l, top, r, b) = self.touch();
        let px = |v: f32| (v * k).round() as usize;
        paper.show(h, (px(l), px(top), px(r), px(b)));
        let more = self.b.moving();
        self.last = more.then_some(now);
        more
    }
}
fn small() -> Result<HWND> {
    let how = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    unsafe { CreateWindowExW(how, w!("Suave.Beads"), PCWSTR::null(), WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None) }
}

/// What the beads are painted on before Windows takes it: one for all of them.
struct Paper {
    dc: HDC,
    bits: HBITMAP,
    old: HGDIOBJ,
    at: *mut u32,
    size: (i32, i32),
    sheet: Sheet,
}
impl Paper {
    fn new() -> Paper {
        Paper { dc: unsafe { CreateCompatibleDC(None) }, bits: HBITMAP::default(), old: HGDIOBJ::default(), at: std::ptr::null_mut(), size: (0, 0), sheet: Sheet::default() }
    }
    fn clear(&mut self) {
        unsafe {
            if !self.bits.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.bits.into());
            }
        }
        (self.bits, self.at, self.size) = (HBITMAP::default(), std::ptr::null_mut(), (0, 0));
    }
    /// Give what was painted to the window `h`.
    fn show(&mut self, h: HWND, touch: (usize, usize, usize, usize)) {
        let size = (self.sheet.w as i32, self.sheet.h as i32);
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        unsafe {
            if size != self.size {
                self.clear();
                let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.0, biHeight: -size.1, biPlanes: 1, biBitCount: 32, ..Default::default() };
                let mut at = std::ptr::null_mut();
                let Ok(bits) = CreateDIBSection(None, &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut at, None, 0) else { return };
                (self.old, self.bits, self.at, self.size) = (SelectObject(self.dc, bits.into()), bits, at as *mut u32, size);
            }
            self.sheet.write(std::slice::from_raw_parts_mut(self.at, (size.0 * size.1) as usize), Some(touch));
            let _ = GdiFlush();
            let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let (all, from) = (SIZE { cx: size.0, cy: size.1 }, POINT::default());
            let _ = UpdateLayeredWindow(h, None, None, Some(&all), Some(self.dc), Some(&from), COLORREF(0), Some(&how), ULW_ALPHA);
        }
    }
}
impl Drop for Paper {
    fn drop(&mut self) {
        self.clear();
        let _ = unsafe { DeleteDC(self.dc) };
    }
}

// ---------------------------------------------------------------- all of them

struct Room {
    wish: Wish,
    covers: Vec<Cover>,
    /// What we hear of each process; 0 is for all of them.
    ears: Vec<(u32, Vec<HWINEVENTHOOK>)>,
    paper: Paper,
    /// Windows that were too busy to take back what is theirs.
    owed: Vec<HWND>,
}
thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
}
/// Windows may call again while we are in the middle of something. What that was about is looked at when it is over.
fn with<T>(f: impl FnOnce(&mut Room) -> T) -> Option<T> {
    ROOM.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.as_mut().map(f)))
}
static MISSED: AtomicBool = AtomicBool::new(false);
fn later() {
    if !MISSED.swap(true, SeqCst) {
        post(LATER);
    }
}

/// The life of the thread.
fn live() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(me) = GetModuleHandleW(None) else { return };
        let arrow = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        for (name, to) in [(w!("Suave.Beads"), heard as unsafe extern "system" fn(_, _, _, _) -> _), (w!("Suave.Beads.Home"), home as _)] {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(to),
                hInstance: me.into(),
                hCursor: arrow,
                lpszClassName: name,
                ..Default::default()
            });
        }
        let none = WINDOW_STYLE(0);
        let Ok(ours) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Suave.Beads.Home"), PCWSTR::null(), none, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None) else {
            return;
        };
        HOME.store(ours.0 as isize, SeqCst);
        // What an earlier run could not give back.
        dress::sweep(false, Duration::ZERO);
        MISSED.store(false, SeqCst);
        obey();
        let mut m = MSG::default();
        'on: loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    break 'on;
                }
                DispatchMessageW(&m);
            }
            let more = with(|r| {
                let Room { covers, wish, paper, .. } = r;
                covers.iter_mut().fold(false, |more, c| c.frame(wish, paper) | more)
            });
            if more == Some(true) {
                // Until the next picture of the screen. Where there is none, at a pace of our own.
                let begun = Instant::now();
                if DwmFlush().is_err() || begun.elapsed() < Duration::from_millis(1) {
                    std::thread::sleep(Duration::from_millis(4));
                }
            } else {
                let _ = WaitMessage();
            }
        }
        HOME.store(0, SeqCst);
        ROOM.with(|r| r.borrow_mut().take());
        let _ = DestroyWindow(ours);
    }
}
/// Look at what is wanted now. Without a wish everything is given back and the thread ends.
fn obey() {
    let w = { ORDER.lock().unwrap_or_else(|e| e.into_inner()).clone() };
    let there = ROOM.with(|r| r.borrow().is_some());
    match w {
        Some(w) if w.anything() => {
            if !there {
                ROOM.with(|r| *r.borrow_mut() = Some(Room { wish: w.clone(), covers: vec![], ears: vec![], paper: Paper::new(), owed: vec![] }));
            }
            with(|r| r.obey(w, there));
        }
        _ => {
            if with(|r| r.leave()) == Some(false) {
                // Somebody is too busy to take back what is theirs. As long as that is so we stay, and ask again.
                return;
            }
            let order = ORDER.lock().unwrap_or_else(|e| e.into_inner());
            if order.as_ref().is_some_and(Wish::anything) {
                // Wanted again in the meantime.
                return post(NEWS);
            }
            ENDS.store(true, SeqCst);
            unsafe { PostQuitMessage(0) };
        }
    }
}
impl Room {
    fn obey(&mut self, w: Wish, again: bool) {
        let was = std::mem::replace(&mut self.wish, w);
        if !again {
            self.listen(0, &[(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER)]);
        }
        let w = self.wish.clone();
        // Those that are something else by now, or nothing any more.
        let (stay, go) = std::mem::take(&mut self.covers).into_iter().partition(|c: &Cover| stays(c, &w));
        self.covers = stay;
        go.into_iter().for_each(|c| self.take_off(c));
        for c in &mut self.covers {
            if was.corners.is_some() && w.corners.is_none() {
                dress::back(c.of, CORNERS);
            }
            if was.titles != w.titles {
                dress::back(c.of, COLOURS | GLASS | NIGHT);
            }
            if was.line && !w.line {
                dress::back(c.of, LINE);
            }
            c.fresh = true;
            c.dye(&w);
            c.look();
        }
        self.scan(None);
    }
    /// Says whether everybody has taken back what is theirs.
    fn leave(&mut self) -> bool {
        for e in self.ears.drain(..).flat_map(|e| e.1) {
            let _ = unsafe { UnhookWinEvent(e) };
        }
        for c in std::mem::take(&mut self.covers) {
            self.take_off(c);
        }
        // A window that is hidden just now is none of the covers, but may still have something of ours.
        let done = dress::sweep(true, Duration::from_millis(400));
        self.owed.clear();
        again(!done);
        done
    }
    fn take_off(&mut self, c: Cover) {
        if let Some(w) = c.window {
            let _ = unsafe { DestroyWindow(w) };
        }
        if !dress::back(c.of, u32::MAX) {
            self.owed.push(c.of);
            again(true);
        }
    }
    /// Those that were too busy before.
    fn repay(&mut self) {
        let covers = &self.covers;
        self.owed.retain(|h| {
            let what = match covers.iter().find(|c| c.of == *h) {
                None => u32::MAX,
                Some(c) if c.kind == Kind::Bare => BUTTONS,
                // Dressed again in the meantime.
                Some(_) => 0,
            };
            unsafe { IsWindow(Some(*h)) }.as_bool() && what != 0 && !dress::back(*h, what)
        });
        again(!self.owed.is_empty());
    }
    fn listen(&mut self, process: u32, what: &[(u32, u32)]) {
        let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let all = what.iter().map(|(a, b)| unsafe { SetWinEventHook(*a, *b, None, Some(told), process, 0, how) }).collect();
        self.ears.push((process, all));
    }
    fn ours(&self, h: HWND) -> Option<Kind> {
        kind(h, &self.wish).filter(|_| tested(h))
    }
    /// Look for windows that are not dressed yet. `new`: one that comes to the front is told of just before it can be seen, and the beads
    /// are there when it opens.
    fn scan(&mut self, new: Option<HWND>) {
        let all: Vec<_> = every().into_iter().filter(|h| Some(*h) == new || unsafe { IsWindowVisible(*h) }.as_bool()).collect();
        // Explorer is there before it has a window.
        let mut hear = vec![whose(unsafe { GetShellWindow() }).1];
        for h in all {
            if self.covers.iter().any(|c| c.of == h) {
                continue;
            }
            if unsafe { IsIconic(h) }.as_bool() && dress::marked(h).0 == 0 {
                // What it is can only be seen when it comes back, and that will be heard.
                if dress::framed(h) && tested(h) {
                    hear.push(whose(h).1);
                }
                continue;
            }
            let Some(kind) = self.ours(h).filter(|_| !dress::taken(h)) else { continue };
            hear.push(whose(h).1);
            let Ok(mut c) = Cover::new(h, kind) else { continue };
            // One that runs with more rights than we have cannot be changed, and keeps its own.
            if matches!(kind, Kind::Explorer | Kind::Windows) && !dress::bare(h) {
                self.take_off(c);
                continue;
            }
            c.b.front.set(leads(h, kind, unsafe { GetForegroundWindow() }) as u8 as f32);
            c.follow();
            c.dye(&self.wish);
            c.look();
            self.covers.push(c);
        }
        hear.dedup();
        for p in hear {
            if p != 0 && self.ears.iter().all(|e| e.0 != p) {
                let what = [
                    (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
                    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                    (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
                    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
                ];
                self.listen(p, &what);
            }
        }
        self.forget(&minimised());
    }
    /// Programs that are gone say nothing any more.
    fn forget(&mut self, down: &[u32]) {
        let shell = whose(unsafe { GetShellWindow() }).1;
        let there: Vec<u32> = self.covers.iter().map(|c| whose(c.of).1).chain([0, shell]).chain(down.iter().copied()).collect();
        let (stay, go) = std::mem::take(&mut self.ears).into_iter().partition(|e| there.contains(&e.0));
        self.ears = stay;
        for e in go.into_iter().flat_map(|e: (u32, Vec<HWINEVENTHOOK>)| e.1) {
            let _ = unsafe { UnhookWinEvent(e) };
        }
    }
    fn front(&mut self, h: HWND) {
        for c in &mut self.covers {
            let on = leads(c.of, c.kind, h);
            if c.front() != on {
                c.b.front.go(on as u8 as f32);
                c.dye(&self.wish);
                c.look();
            }
            // Whatever has come to the front may have changed the order.
            c.follow();
        }
    }
    fn gone(&mut self, n: usize) {
        let c = self.covers.remove(n);
        c.window.map(|w| unsafe { DestroyWindow(w) });
    }
    fn catch_up(&mut self) {
        while let Some(n) = self.covers.iter().position(|c| !unsafe { IsWindow(Some(c.of)) }.as_bool()) {
            self.gone(n);
        }
        self.scan(None);
        self.front(unsafe { GetForegroundWindow() });
    }
}
/// Look at what is owed once a second, or no longer.
fn again(on: bool) {
    let h = HWND(HOME.load(SeqCst) as _);
    unsafe {
        if on {
            SetTimer(Some(h), 1, 1000, None);
        } else {
            let _ = KillTimer(Some(h), 1);
        }
    }
}
/// Tests touch only the windows they have opened themselves.
#[cfg(feature = "tour")]
fn tested(h: HWND) -> bool {
    std::env::var("SUAVE_BEADS_ONLY").map_or(true, |v| v.split(',').any(|o| o.parse() == Ok(h.0 as isize)))
}
#[cfg(not(feature = "tour"))]
fn tested(_: HWND) -> bool {
    true
}
fn by_hand() -> bool {
    !cfg!(feature = "tour") || std::env::var_os("SUAVE_BEADS_ONLY").is_none()
}

unsafe extern "system" fn home(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        NEWS => obey(),
        LATER => {
            MISSED.store(false, SeqCst);
            with(|r| r.catch_up());
        }
        // Somebody still has something of ours.
        WM_TIMER => {
            if with(|r| r.covers.is_empty() && !r.wish_stands()) == Some(true) {
                obey();
            } else {
                with(|r| r.repay());
            }
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
unsafe extern "system" fn told(_: HWINEVENTHOOK, what: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    let order = what == EVENT_OBJECT_REORDER;
    if if order { h != unsafe { GetDesktopWindow() } } else { object != OBJID_WINDOW.0 || child != 0 } {
        return;
    }
    let known = with(|r| {
        if order {
            // A window has been put above others without coming to the front.
            for c in r.covers.iter_mut().filter(|c| c.shown) {
                if unsafe { GetWindow(c.of, GW_HWNDPREV) }.ok() != c.window {
                    c.follow();
                }
            }
        } else if what == EVENT_SYSTEM_FOREGROUND {
            if r.ours(h).is_some() {
                r.scan(Some(h));
            }
            r.front(h);
        } else if let Some(n) = r.covers.iter().position(|c| c.of == h) {
            match what {
                _ if !unsafe { IsWindow(Some(h)) }.as_bool() => r.gone(n),
                EVENT_OBJECT_DESTROY => r.gone(n),
                // Another tab, which may have another strip.
                EVENT_OBJECT_NAMECHANGE => r.covers[n].look(),
                // Only now it can be seen how high its bar is.
                EVENT_SYSTEM_MINIMIZEEND if r.ours(h).is_some_and(|k| k != r.covers[n].kind) => {
                    let c = r.covers.remove(n);
                    r.take_off(c);
                    r.scan(Some(h));
                }
                EVENT_SYSTEM_MINIMIZEEND => {
                    r.covers[n].dye(&r.wish);
                    r.covers[n].follow();
                }
                _ => r.covers[n].follow(),
            }
        } else if matches!(what, EVENT_OBJECT_SHOW | EVENT_SYSTEM_MINIMIZEEND) && r.ours(h).is_some() {
            r.scan(Some(h));
        }
    });
    if known.is_none() {
        later();
    }
}
fn spot(lp: LPARAM) -> (f32, f32) {
    ((lp.0 & 0xFFFF) as i16 as f32, (lp.0 >> 16 & 0xFFFF) as i16 as f32)
}
unsafe extern "system" fn heard(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mine = |f: &mut dyn FnMut(&mut Cover)| {
        with(|r| {
            if let Some(c) = r.covers.iter_mut().find(|c| c.window == Some(h)) {
                f(c)
            }
        });
    };
    let (x, y) = spot(lp);
    unsafe {
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                mine(&mut |c| _ = c.aim(Some((x / c.scale, y / c.scale))));
            }
            // Tried out without a hand, there is no pointer here that could leave.
            WM_MOUSELEAVE if by_hand() || wp.0 == 7 => mine(&mut |c| {
                if c.down.is_none() {
                    c.aim(None);
                }
            }),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(h);
                let mut strip = None;
                mine(&mut |c| {
                    let at = (x / c.scale, y / c.scale);
                    c.down = c.under(at.0, at.1);
                    c.aim(Some(at));
                    if c.down.is_none() {
                        strip = Some((c.of, c.twice()));
                    }
                });
                // Beside the beads, on such a patch, it is a title bar like any other: it moves its window, and twice makes it
                // large.
                if let Some((of, twice)) = strip {
                    let _ = ReleaseCapture();
                    if !waits(of) {
                        let _ = SetForegroundWindow(of);
                        if twice {
                            press(of, 1);
                        } else {
                            let _ = PostMessageW(Some(of), WM_SYSCOMMAND, WPARAM(SC_MOVE as usize | HTCAPTION as usize), LPARAM(0));
                        }
                    }
                }
            }
            WM_LBUTTONUP => {
                let mut act = None;
                mine(&mut |c| {
                    let was = c.down.take();
                    let on = c.aim(Some((x / c.scale, y / c.scale)));
                    act = on.filter(|_| on == was).map(|n| (c.of, n));
                });
                let _ = ReleaseCapture();
                if let Some((of, n)) = act.filter(|a| !waits(a.0)) {
                    press(of, n);
                    mine(&mut |c| _ = c.aim(None));
                }
            }
            // The press was taken from us: nothing comes of it.
            WM_CAPTURECHANGED => mine(&mut |c| {
                if lp.0 != h.0 as isize && c.down.take().is_some() {
                    c.aim(None);
                }
            }),
            WM_TIMER => mine(&mut |c| c.looked()),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}
/// What a button of Windows says to its window. Many programs listen to that, to stay beside the clock when they are closed for example.
fn press(of: HWND, n: usize) {
    let what = match n {
        0 => SC_MINIMIZE,
        1 if unsafe { IsZoomed(of) }.as_bool() => SC_RESTORE,
        1 => SC_MAXIMIZE,
        _ => SC_CLOSE,
    };
    let _ = unsafe { PostMessageW(Some(of), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0)) };
}
/// The programs that have a window with a frame that is minimised.
fn minimised() -> Vec<u32> {
    every().into_iter().filter(|h| unsafe { IsIconic(*h) }.as_bool() && dress::framed(*h) && tested(*h)).map(|h| whose(h).1).collect()
}
impl Room {
    /// Is anything still wanted of us, as was last said?
    fn wish_stands(&self) -> bool {
        ORDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(Wish::anything)
    }
}
impl Cover {
    /// Was this the second press in the same place?
    fn twice(&mut self) -> bool {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let near = |a: i32, b: i32| (a - b).abs() <= 4;
        let long = unsafe { GetDoubleClickTime() } as u128;
        let twice = self.pressed.take().is_some_and(|(t, q)| t.elapsed().as_millis() < long && near(p.x, q.x) && near(p.y, q.y));
        if !twice {
            self.pressed = Some((Instant::now(), p));
        }
        twice
    }
}

/// `--beads <seconds> <window>...`: dress these windows for a while, and nothing else. For trying it out.
#[cfg(feature = "tour")]
pub fn trial(args: &[String]) {
    if args.first().is_some_and(|a| a == "sweep") {
        // As the guard does it when we have fallen.
        return println!("all given back: {}", dress::sweep(false, Duration::from_secs(4)));
    }
    let long = args.first().and_then(|a| a.parse().ok()).unwrap_or(5.0);
    std::env::set_var("SUAVE_BEADS_ONLY", args[1..].join(","));
    let on = |k: &str| std::env::var(k).is_ok();
    let (dark, hue) = (!on("BEADS_LIGHT"), 42.0);
    let corners = on("BEADS_SQUARE").then_some(Round::Square).or(on("BEADS_SMALL").then_some(Round::Small));
    let wish = Wish {
        beads: !on("BEADS_BARE"),
        painted: on("BEADS_PAINTED"),
        corners,
        line: true,
        titles: match (on("BEADS_GLASS"), on("BEADS_PLAIN")) {
            (true, _) => Titles::Glass,
            (_, true) => Titles::Windows,
            _ => Titles::Colour,
        },
        skin: skin(dark, hue, 1.0),
        other: skin(!dark, hue, 1.0),
        dark,
        still: on("BEADS_STILL"),
    };
    let until = Instant::now() + Duration::from_secs_f32(long);
    wear(wish.clone());
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(250).min(until.saturating_duration_since(Instant::now())));
        if on("BEADS_AGAIN") {
            wear(wish.clone());
        }
    }
    off();
}
