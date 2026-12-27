//! The bar of snap layouts that Windows lets down from the upper edge while a window is dragged there. Under a bar of ours only its lower
//! lip would be seen. While ours stands there it is turned off, by the switch Windows has for it in its own settings, and what that was
//! before is written down first, as for the banners.
use super::toast::Switch;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
/// What the last one asked for wants, and one at a time.
static WISH: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<()> = Mutex::new(());

fn switch() -> Switch {
    Switch::of("snapbar", KEY, "EnableSnapBar")
}
/// Put it away, or give it back as it was. Giving back is done when this returns, for it may be the last thing we do. Asked to put it
/// away once more it does nothing: whoever has turned it on again in the settings of Windows meanwhile is to have it.
pub fn away(yes: bool) {
    if WISH.swap(yes, SeqCst) && yes {
        return;
    }
    let act = move || {
        let changed = {
            let _turn = TURN.lock();
            let s = switch();
            let was = s.now();
            match WISH.load(SeqCst) {
                true if was != Some(0) => _ = s.put_away(),
                true => (),
                false => s.bring_back(),
            }
            s.now() != was
        };
        if changed {
            // Whoever keeps the switch in mind looks at it again. Words can only be sent along by waiting for each window, and one that
            // hangs is not waited for.
            let words = LPARAM(w!("TraySettings").as_ptr() as isize);
            let _ = unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), words, SMTO_ABORTIFHUNG, 100, None) };
        }
    };
    // Never from the thread that draws: our own windows are told as well.
    if yes {
        super::spawn("snap", act);
    } else {
        let _ = std::thread::Builder::new().name("snap".into()).spawn(act).map(|t| t.join());
    }
}
/// Is there still something of ours in the settings of Windows?
pub fn ours() -> bool {
    switch().was().is_some()
}
