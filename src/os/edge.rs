//! Room for the bar at the upper edge of the screen, so that maximised windows leave it free.
//!
//! Explorer hands it out (SHAppBarMessage) to a window, and takes it back by itself within some 50 ms when that window is gone, also when
//! its process was killed. So no helper is needed. All questions are asked by one thread that is only there while room is taken,
//! because Explorer may take seconds to answer.
use super::Screen;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONULL};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Keeps the room for as long as it lives.
#[derive(Debug)]
pub struct Edge {
    ticket: u64,
}
#[derive(Clone, Copy)]
struct Wish {
    ticket: u64,
    screen: isize,
    place: RECT,
}
/// What is wanted, by whoever holds an `Edge`, and how far the thread has come with it.
struct Plan {
    wishes: Vec<Wish>,
    last: u64,
    running: bool,
    /// Its id, once it hears messages.
    thread: u32,
    /// Changes so far, and how many of them have been carried out.
    asked: u64,
    done: u64,
}
static PLAN: Mutex<Plan> = Mutex::new(Plan { wishes: vec![], last: 0, running: false, thread: 0, asked: 0, done: 0 });
static DONE: Condvar = Condvar::new();
fn plan() -> MutexGuard<'static, Plan> {
    PLAN.lock().unwrap_or_else(|e| e.into_inner())
}
impl Plan {
    fn changed(&mut self) {
        self.asked += 1;
        if !self.running {
            self.running = true;
            super::spawn("edge", work);
        } else if self.thread != 0 {
            let _ = unsafe { PostThreadMessageW(self.thread, CHANGED, WPARAM(0), LPARAM(0)) };
        }
    }
}
impl Edge {
    /// `px` pixels at the top of this screen, below nothing else. Must never block the caller: Explorer answers these questions, and
    /// it may be busy or gone for seconds.
    /// While another one for the same screen still lives the newer one counts, so that windows move once when they are exchanged.
    /// It is always asked for at the very edge, whatever place `screen` names: Explorer pushes a bar down below those of others, but
    /// never up again, and a place that was measured while an older strip was still there would keep a gap above it.
    pub fn take(screen: &Screen, px: i32) -> Edge {
        let edge = info(screen.id).map_or(RECT { left: screen.x, top: screen.y, right: screen.x + screen.w, bottom: screen.y + screen.h }, |i| i.rcMonitor);
        let mut p = plan();
        p.last += 1;
        let ticket = p.last;
        let place = RECT { bottom: edge.top + px, ..edge };
        p.wishes.push(Wish { ticket, screen: screen.id, place });
        p.changed();
        Edge { ticket }
    }
}
impl Drop for Edge {
    fn drop(&mut self) {
        let mut p = plan();
        p.wishes.retain(|w| w.ticket != self.ticket);
        p.changed();
    }
}
/// Wait until all that was given back has really arrived. False if it has not by then, because Explorer is busy or gone: what `room`
/// says may still be without our strip, so better ask again a little later than build on it. That does not go on forever: some seconds
/// after Explorer has agreed, what there is counts.
pub fn settle(most: Duration) -> bool {
    let p = plan();
    let goal = p.asked;
    let (p, _) = DONE.wait_timeout_while(p, most, |p| p.done < goal).unwrap_or_else(|e| e.into_inner());
    p.done >= goal
}

fn info(screen: isize) -> Option<MONITORINFO> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(screen as *mut _), &mut i) }.as_bool().then_some(i)
}

const CHANGED: u32 = WM_APP;
/// What Explorer tells the window that holds the room.
const NEWS: u32 = WM_APP + 1;
/// Room that Explorer has given to a window of ours.
struct Bar {
    wish: Wish,
    window: HWND,
    top: Cell<i32>,
}
/// Such a question is under way. When the tray is ours it arrives there, and points to our own memory; from anybody else at any other
/// time, that is not to be believed.
pub(super) static ASKING: AtomicBool = AtomicBool::new(false);
impl Bar {
    fn ask(&self, what: u32, rc: RECT) -> RECT {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.window, uCallbackMessage: NEWS, uEdge: ABE_TOP, rc, ..Default::default() };
        ASKING.store(true, SeqCst);
        unsafe { SHAppBarMessage(what, &mut d) };
        ASKING.store(false, SeqCst);
        d.rc
    }
    fn take(&self) {
        // One that is known already is left as it is; an Explorer that has just started knows nobody.
        super::trace("room asked for");
        self.ask(ABM_NEW, RECT::default());
        self.put(self.free());
        super::trace("room given");
    }
    /// Bars of other programs that were there first push ours down.
    fn free(&self) -> i32 {
        self.ask(ABM_QUERYPOS, self.wish.place).top
    }
    fn put(&self, top: i32) {
        let want = self.wish.place;
        self.top.set(top);
        // They do not make it thinner.
        self.ask(ABM_SETPOS, RECT { top, bottom: top + want.bottom - want.top, ..want });
    }
    /// Something else has changed. Only a new place is worth asking for: every bar hears of it when one is put somewhere, and two
    /// of them would answer each other forever.
    fn follow(&self) {
        let top = self.free();
        if top != self.top.get() {
            self.put(top);
        }
    }
    fn leave(self) -> Gone {
        let place = self.wish.place;
        let ours = self.top.get() + place.bottom - 2 * place.top;
        let taken = above(&self.wish).map_or(ours, |a| a.max(ours));
        self.ask(ABM_REMOVE, RECT::default());
        Gone { bar: self, taken, since: Instant::now() }
    }
}
/// How much of the screen all bars together have taken from its top.
fn above(w: &Wish) -> Option<i32> {
    // A screen that changes may be known by another name afterwards.
    let i = info(w.screen).or_else(|| info(unsafe { MonitorFromPoint(POINT { x: w.place.left, y: w.place.top }, MONITOR_DEFAULTTONULL) }.0 as isize))?;
    Some(i.rcWork.top - i.rcMonitor.top)
}
/// Room that was given back. Explorer answers first and makes the room afterwards.
struct Gone {
    /// Its window stays until then, because it hears when the room changes.
    bar: Bar,
    /// As much was taken with our strip.
    taken: i32,
    since: Instant,
}
/// So long after Explorer has agreed nothing more will come: the bar of another program may have stayed where ours had pushed it.
const ENOUGH: Duration = Duration::from_secs(5);
impl Gone {
    /// Also true if the strip has never been there, or if its screen is gone.
    fn arrived(&self) -> bool {
        above(&self.bar.wish).is_none_or(|a| a < self.taken) || self.since.elapsed() > ENOUGH
    }
}
impl Drop for Bar {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}
unsafe extern "system" fn hear(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Whoever closes all windows of a program means those that can be seen. Without this one the room would be lost.
    if m == WM_CLOSE {
        return LRESULT(0);
    }
    if m == NEWS {
        // Only a message that is posted comes out of the loop below, where the bars are known.
        if wp.0 as u32 == ABN_POSCHANGED {
            let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), NEWS, WPARAM(h.0 as usize), LPARAM(0)) };
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}
fn window() -> Option<HWND> {
    let name = w!("Suave.Edge");
    unsafe {
        let ours = GetModuleHandleW(None).ok()?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), hInstance: ours, lpszClassName: name, ..Default::default() });
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(ours), None).ok()
    }
}
fn work() {
    let mut m = MSG::default();
    // Asking once makes the queue; before that nobody can post anything to us.
    let _ = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE) };
    let mut bars: Vec<Bar> = vec![];
    let mut gone: Vec<Gone> = vec![];
    plan().thread = unsafe { GetCurrentThreadId() };
    loop {
        let (asked, wishes) = {
            let p = plan();
            (p.asked, p.wishes.clone())
        };
        carry_out(&wishes, &mut bars, &mut gone);
        loop {
            gone.retain(|g| !g.arrived());
            if gone.is_empty() {
                let mut p = plan();
                p.done = asked;
                DONE.notify_all();
                if p.asked == asked && p.wishes.is_empty() {
                    (p.running, p.thread) = (false, 0);
                    return;
                }
            }
            // Windows sends a message to every window when the room changes. The time is only there in case it does not.
            unsafe { MsgWaitForMultipleObjects(None, false, if gone.is_empty() { INFINITE } else { 50 }, QS_ALLINPUT) };
            if heard(&bars) {
                break;
            }
        }
    }
}
/// Deal with what has come in. True if something else is wanted now.
fn heard(bars: &[Bar]) -> bool {
    let (mut m, mut changed) = (MSG::default(), false);
    while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
        match (m.hwnd.is_invalid(), m.message) {
            (true, CHANGED) => changed = true,
            // Explorer tells that a bar above ours has come or gone.
            (true, NEWS) => bars.iter().filter(|b| b.window.0 as usize == m.wParam.0).for_each(Bar::follow),
            _ => _ = unsafe { DispatchMessageW(&m) },
        }
    }
    changed
}
fn carry_out(wishes: &[Wish], bars: &mut Vec<Bar>, gone: &mut Vec<Gone>) {
    // The newest wish for a screen is the one that counts.
    let newest = |screen| wishes.iter().rev().find(|w| w.screen == screen);
    let mut k = 0;
    while k < bars.len() {
        match newest(bars[k].wish.screen) {
            None => gone.push(bars.swap_remove(k).leave()),
            Some(w) => {
                if w.ticket != bars[k].wish.ticket {
                    // Also when nothing about it is new: it is asked for again after Explorer has been started again.
                    bars[k].wish = *w;
                    bars[k].take();
                }
                k += 1;
            }
        }
    }
    for w in wishes {
        if !bars.iter().any(|b| b.wish.screen == w.screen) {
            let (Some(wish), Some(window)) = (newest(w.screen), window()) else { continue };
            // What is taken again will not come back.
            gone.retain(|g| g.bar.wish.screen != w.screen);
            let bar = Bar { wish: *wish, window, top: Cell::new(0) };
            bar.take();
            bars.push(bar);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{room, screens};
    use super::*;
    /// Moves the windows of whoever sits in front of the screen, for about a second.
    #[test]
    #[ignore]
    fn room_comes_and_goes() {
        let Some(s) = screens().into_iter().next() else { return };
        let before = room(s.id);
        let old = Edge::take(&s, 40);
        assert!(settle(Duration::from_secs(2)));
        std::thread::sleep(Duration::from_millis(300));
        let taken = room(s.id);
        // The new one is made before the old one goes, by somebody who has measured the screen with the old one still there.
        let new = Edge::take(&Screen { y: s.y + 40, h: s.h - 40, ..s.clone() }, 44);
        drop(old);
        let mut arrived = settle(Duration::from_secs(2));
        std::thread::sleep(Duration::from_millis(300));
        let exchanged = room(s.id);
        drop(new);
        arrived &= settle(Duration::from_secs(2));
        let after = room(s.id);
        assert_eq!(before, after);
        assert!(arrived);
        let (_, top, _, h) = before.unwrap_or_default();
        assert_eq!(taken.map(|r| (r.1, r.3)), Some((top + 40, h - 40)));
        assert_eq!(exchanged.map(|r| (r.1, r.3)), Some((top + 44, h - 44)));
        assert!(!plan().running);
    }
    #[test]
    fn nothing_to_wait_for() {
        let begun = Instant::now();
        assert!(settle(Duration::from_secs(5)));
        assert!(begun.elapsed() < Duration::from_secs(5));
    }
    /// Nothing is asked of Explorer here: the strip is only as if it had been there.
    #[test]
    fn what_has_not_come_back_is_not_called_so() {
        let Some(s) = screens().into_iter().next() else { return };
        let Some(i) = info(s.id) else { return };
        let wish = Wish { ticket: 0, screen: s.id, place: i.rcMonitor };
        let now = above(&wish).unwrap_or_default();
        let gone = |wish, taken, since| Gone { bar: Bar { wish, window: HWND::default(), top: Cell::new(0) }, taken, since };
        assert!(!gone(wish, now, Instant::now()).arrived());
        assert!(gone(wish, now + 40, Instant::now()).arrived());
        assert!(Instant::now().checked_sub(ENOUGH * 2).is_none_or(|t| gone(wish, now, t).arrived()));
        // The same screen under a new name, and one that was taken away.
        assert!(!gone(Wish { screen: 0, ..wish }, now, Instant::now()).arrived());
        let far = RECT { left: -30_000, top: -30_000, right: -29_000, bottom: -29_000 };
        assert!(gone(Wish { screen: 0, place: far, ..wish }, now, Instant::now()).arrived());
    }
    #[test]
    fn it_cannot_be_closed_from_outside() {
        let Some(h) = window() else { return };
        unsafe {
            SendMessageW(h, WM_CLOSE, None, None);
            SendMessageW(h, WM_SYSCOMMAND, Some(WPARAM(SC_CLOSE as usize)), None);
            assert!(IsWindow(Some(h)).as_bool());
            assert!(DestroyWindow(h).is_ok());
        }
    }
}
