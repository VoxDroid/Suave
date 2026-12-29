//! What Suave changes on the windows of other programs: whether Windows paints their buttons, how round their corners are, the colours of
//! their title bar and the line around them. Nothing is loaded into anybody. All of it is asked for from outside, and a window that is
//! changed gets a mark first, which says whose doing it is and what: so whoever cleans up, now or after a fall, can give all of it back.
use super::window::{class, every, whose};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_TIMEOUT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::*;

const MARK: PCWSTR = w!("Suave.Dress");
/// What can be changed on a window.
pub const BUTTONS: u32 = 1;
pub const COLOURS: u32 = 2;
pub const LINE: u32 = 4;
pub const CORNERS: u32 = 8;
pub const GLASS: u32 = 16;
pub const NIGHT: u32 = 32;
/// Above these the mark keeps what Windows said was there before, four bits for each: the glass, the corners, and whether it was dark.
const WAS: [(u32, DWMWINDOWATTRIBUTE, u32); 3] = [(GLASS, DWMWA_SYSTEMBACKDROP_TYPE, 8), (CORNERS, DWMWA_WINDOW_CORNER_PREFERENCE, 12), (NIGHT, DWMWA_USE_IMMERSIVE_DARK_MODE, 16)];

/// Beside them: it was as dark or light as Windows said that programs are to be.
const ALONG: u32 = 1 << 20;

/// Which process has changed it, and what.
pub fn marked(h: HWND) -> (u32, u32) {
    let v = unsafe { GetPropW(h, MARK) }.0 as usize as u64;
    (v as u32, (v >> 32) as u32 & 0xFF)
}
/// Before anything is changed. False where it may not be: that program runs with more rights than we have.
fn mark(h: HWND, what: u32) -> bool {
    let before = (unsafe { GetPropW(h, MARK) }.0 as usize as u64 >> 32) as u32;
    let mut all = before | what;
    for (of, how, at) in WAS {
        // Only the first time: afterwards it is ours that is there.
        if what & of != 0 && before & of == 0 {
            all = all & !(15 << at) | (asked(h, how) & 15) << at;
        }
    }
    if all == before && marked(h).0 == std::process::id() {
        return true;
    }
    if all & NIGHT != 0 && before & NIGHT == 0 {
        // One that goes along with Windows is to have what Windows is by then, and not what it was.
        all |= ((all >> 16 & 15 != 0) == super::wishes().dark) as u32 * ALONG;
    }
    let v = std::process::id() as u64 | (all as u64) << 32;
    unsafe { SetPropW(h, MARK, Some(HANDLE(v as usize as _))) }.is_ok()
}
/// Tried out beside a Suave that runs: this window is ours, before that one has seen it.
#[cfg(feature = "tour")]
pub fn claim(h: HWND) -> bool {
    // Nothing has been changed on it yet, whoever has put a name on it.
    marked(h).1 == 0 && unsafe { SetPropW(h, MARK, Some(HANDLE(std::process::id() as usize as _))) }.is_ok()
}
pub fn lives(process: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) else { return false };
        let there = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(p);
        there
    }
}
/// Does another Suave that is still there look after this window?
pub fn taken(h: HWND) -> bool {
    let who = marked(h).0;
    who != 0 && who != std::process::id() && lives(who)
}
pub fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(h, GWL_STYLE) as u32 }
}
/// Have Windows paint the buttons of a window, or not. Says whether it is as wanted afterwards.
fn buttons(h: HWND, on: bool) -> bool {
    unsafe {
        // A window that hangs would hold us up as well.
        if IsHungAppWindow(h).as_bool() {
            return false;
        }
        let wanted = |s: isize| if on { s | WS_SYSMENU.0 as isize } else { s & !(WS_SYSMENU.0 as isize) };
        let s = GetWindowLongPtrW(h, GWL_STYLE);
        if wanted(s) != s {
            // Changing it waits for the window. One that is busy is left for later.
            if SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, None).0 == 0 {
                return false;
            }
            // All of it is written at once, so what the program has changed in the meantime has to be in it: that it is seen, above all.
            SetWindowLongPtrW(h, GWL_STYLE, wanted(GetWindowLongPtrW(h, GWL_STYLE)));
            let how = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, how);
        }
        let s = GetWindowLongPtrW(h, GWL_STYLE);
        wanted(s) == s
    }
}
/// What Windows says of a window, 0 if nothing.
fn asked(h: HWND, what: DWMWINDOWATTRIBUTE) -> u32 {
    let mut v = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(h, what, &mut v as *mut _ as _, 4) };
    v
}
/// Does a window say that its bar is a dark one?
pub fn dark(h: HWND) -> bool {
    asked(h, DWMWA_USE_IMMERSIVE_DARK_MODE) != 0
}
fn tell(h: HWND, what: DWMWINDOWATTRIBUTE, v: u32) -> bool {
    unsafe { DwmSetWindowAttribute(h, what, &v as *const u32 as _, 4) }.is_ok()
}
/// A window goes without its buttons from now on. It has to be asked again now and then: Explorer puts them back when it changes its bar.
pub fn bare(h: HWND) -> bool {
    mark(h, BUTTONS) && buttons(h, false)
}
/// The colours of a title bar that Windows paints: what is behind the words, and they themselves. As red, green and blue in one number.
pub fn paint(h: HWND, bar: u32, words: u32) {
    if mark(h, COLOURS) {
        tell(h, DWMWA_CAPTION_COLOR, bar);
        tell(h, DWMWA_TEXT_COLOR, words);
    }
}
/// Glass in the title bar, which Windows blurs live. `dark`: whether it is dark glass, for a bar that Windows paints as well. Where the
/// program paints the bar it has to stay as it is, and so does what Windows paints under it: a colour there would never go again.
pub fn glass(h: HWND, dark: Option<bool>) {
    if let Some(dark) = dark.filter(|_| mark(h, NIGHT | COLOURS)) {
        tell(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
        tell(h, DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE);
    }
    if mark(h, GLASS) {
        tell(h, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0 as u32);
    }
}
pub fn words(h: HWND, c: u32) {
    if mark(h, COLOURS) {
        tell(h, DWMWA_TEXT_COLOR, c);
    }
}
pub fn line(h: HWND, c: u32) {
    if mark(h, LINE) {
        tell(h, DWMWA_BORDER_COLOR, c);
    }
}
/// How round the corners of a window are, of what Windows offers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Round {
    Small,
    Square,
}
pub fn corners(h: HWND, r: Round) {
    if mark(h, CORNERS) {
        tell(h, DWMWA_WINDOW_CORNER_PREFERENCE, if r == Round::Small { DWMWCP_ROUNDSMALL } else { DWMWCP_DONOTROUND }.0 as u32);
    }
}
/// Give a window back these of the things that were changed on it. False if it does not take them now: then the mark stays.
pub fn back(h: HWND, what: u32) -> bool {
    let (who, all) = marked(h);
    let what = all & what;
    // One that has no title bar just now, for a film, has kept the style it had before, and will write that back: later, then.
    if what & BUTTONS != 0 && (style(h) & WS_CAPTION.0 != WS_CAPTION.0 || !buttons(h, true)) {
        return false;
    }
    if what & COLOURS != 0 {
        tell(h, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT);
        tell(h, DWMWA_TEXT_COLOR, DWMWA_COLOR_DEFAULT);
    }
    if what & LINE != 0 {
        tell(h, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
    }
    let v = (unsafe { GetPropW(h, MARK) }.0 as usize as u64 >> 32) as u32;
    for (_, how, at) in WAS.into_iter().filter(|w| what & w.0 != 0) {
        let was = if how == DWMWA_USE_IMMERSIVE_DARK_MODE && v & ALONG != 0 { super::wishes().dark as u32 } else { v >> at & 15 };
        tell(h, how, was);
    }
    let left = if all & !what == 0 { 0 } else { v & !what };
    unsafe {
        if left == 0 {
            let _ = RemovePropW(h, MARK);
        } else {
            let _ = SetPropW(h, MARK, Some(HANDLE((who as u64 | (left as u64) << 32) as usize as _)));
        }
    }
    true
}
/// Give everything back that a Suave which is gone has changed, and with `ours` what this one has. Some windows may hang for a while, so
/// it goes on as long as `patience` for those. True when nothing is left.
pub fn sweep(ours: bool, patience: Duration) -> bool {
    let begun = Instant::now();
    loop {
        let mine = |who: u32| who != 0 && if who == std::process::id() { ours } else { !lives(who) };
        let left = every().into_iter().filter(|h| mine(marked(*h).0)).filter(|h| !back(*h, u32::MAX)).count();
        if left == 0 || begun.elapsed() >= patience {
            return left == 0;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// A window as a program shows it to people, with a title bar: no menu, no tip, no palette, and none of ours.
pub fn framed(h: HWND) -> bool {
    let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    let whole = WS_CAPTION.0;
    style(h) & whole == whole
        && style(h) & WS_CHILD.0 == 0
        && ex & WS_EX_TOOLWINDOW.0 == 0
        && whose(h).1 != std::process::id()
        && (!class(h).starts_with("Suave") || cfg!(feature = "tour") && class(h) == "Suave.Test")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On a window of our own, that is never shown.
    #[test]
    fn what_was_taken_comes_back() {
        let how = WS_OVERLAPPEDWINDOW;
        let h = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, how, 0, 0, 300, 200, None, None, None, None) }.unwrap();
        let has = |h| style(h) & WS_SYSMENU.0 != 0;
        assert!(has(h) && marked(h) == (0, 0));
        assert!(bare(h) && !has(h));
        corners(h, Round::Square);
        assert_eq!(marked(h), (std::process::id(), BUTTONS | CORNERS));
        // One thing alone, and then all that is left.
        assert!(back(h, CORNERS) && !has(h) && marked(h).1 == BUTTONS);
        assert!(back(h, u32::MAX) && has(h) && marked(h) == (0, 0));
        // Nothing was changed: nothing to give back, also twice.
        assert!(back(h, u32::MAX) && has(h));
        // Whoever cleans up leaves alone what somebody who lives looks after, and takes what one has left who is gone.
        assert!(bare(h));
        assert!(!lives(u32::MAX - 3));
        unsafe { SetPropW(h, MARK, Some(HANDLE(((u32::MAX - 3) as u64 | (BUTTONS as u64) << 32) as usize as _))) }.unwrap();
        assert!(back(h, u32::MAX) && has(h) && marked(h) == (0, 0));
        let _ = unsafe { DestroyWindow(h) };
    }
}
