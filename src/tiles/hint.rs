//! Where a window will stand that is being pulled by its title: a pane in Suave's colour, below it and above all others. It has a thread and
//! a window of its own for as long as somebody pulls, for it moves with every picture while the thread that tiles waits for other programs.
use crate::motion::Spring;
use crate::os::hwnd;
use crate::tile::Place;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

/// This much of its colour covers what is below it.
const ALPHA: f32 = 84.0;

/// Gone, with a moment to fade, when this is dropped.
pub struct Hint(Sender<Option<Place>>);
impl Hint {
    /// `over`: the window that is pulled. `ink` as Windows has colours, `speed` as for a spring; 0 is at once.
    pub fn new(over: isize, ink: u32, speed: f32) -> Option<Hint> {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("hint".into()).stack_size(256 << 10).spawn(move || live(over, ink, speed, rx)).ok()?;
        Some(Hint(tx))
    }
    pub fn show(&self, at: Option<Place>) {
        let _ = self.0.send(at);
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
fn live(over: isize, ink: u32, speed: f32, rx: Receiver<Option<Place>>) {
    // Nothing is made before there is something to show: most windows are only moved a little, or by their edge.
    let Some(first) = rx.iter().flatten().next() else { return };
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(me) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: me.into(), lpszClassName: w!("Suave.Hint"), style: CS_HREDRAW | CS_VREDRAW, ..Default::default() };
        RegisterClassW(&class);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let Ok(h) = CreateWindowExW(ex, w!("Suave.Hint"), None, WS_POPUP, first.x, first.y, first.w, first.h, None, None, Some(me.into()), None) else { return };
        let brush = CreateSolidBrush(COLORREF(ink));
        SetClassLongPtrW(h, GCLP_HBRBACKGROUND, brush.0 as isize);
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &ink as *const _ as _, 4);
        glide(h, over, first, if speed > 0.0 { speed } else { 1000.0 }, &rx);
        let _ = DestroyWindow(h);
        let _ = DeleteObject(brush.into());
    }
}
fn glide(h: HWND, over: isize, first: Place, speed: f32, rx: &Receiver<Option<Place>>) {
    let parts = |p: Place| [p.x, p.y, p.w, p.h].map(|v| v as f32);
    let mut at = parts(first).map(|v| Spring::px(v, speed));
    let mut alpha = Spring::px(0.0, speed);
    alpha.go(ALPHA);
    let (mut last, mut over_is_gone, mut shown) = (Instant::now(), false, None);
    loop {
        loop {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    // One that had faded does not come flying from where it was.
                    let new = alpha.x < 1.0;
                    for (s, v) in at.iter_mut().zip(parts(p)) {
                        if new {
                            s.set(v);
                        }
                        s.go(v);
                    }
                    alpha.go(ALPHA);
                }
                Ok(None) => alpha.go(0.0),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    alpha.go(0.0);
                    over_is_gone = true;
                    break;
                }
            }
        }
        let dt = last.elapsed().as_secs_f32().min(0.034);
        last = Instant::now();
        at.iter_mut().chain([&mut alpha]).for_each(|s| _ = s.step(dt));
        if over_is_gone && alpha.x < 1.0 {
            return;
        }
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            let [x, y, w, t] = at.map(|s| s.x.round() as i32);
            let now = (x, y, w.max(1), t.max(1), alpha.x.round().clamp(0.0, 255.0) as u8);
            if shown != Some(now) {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), now.4, LWA_ALPHA);
                let _ = SetWindowPos(h, Some(hwnd(over)), now.0, now.1, now.2, now.3, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
                shown = Some(now);
            }
            if DwmFlush().is_err() {
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
        }
    }
}
