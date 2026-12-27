//! The bar of snap layouts that Windows lets down from the upper edge while a window is dragged there. Under a bar of ours only its lower
//! lip would be seen. While ours stands there it is turned off, by the switch Windows has for it in its own settings, and what that was
//! before is written down first, as for the banners.
use super::toast::Switch;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendNotifyMessageW, HWND_BROADCAST, WM_SETTINGCHANGE};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
/// What the last one asked for wants, and one at a time.
static WISH: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<()> = Mutex::new(());

fn switch() -> Switch {
    Switch::of("snapbar", KEY, "EnableSnapBar")
}
/// Put it away, or give it back as it was. Giving back is done when this returns, for it may be the last thing we do.
pub fn away(yes: bool) {
    WISH.store(yes, SeqCst);
    let act = move || {
        let _turn = TURN.lock();
        let s = switch();
        let was = s.now();
        match WISH.load(SeqCst) {
            true if was != Some(0) => _ = s.put_away(),
            true => (),
            false => s.bring_back(),
        }
        if s.now() != was {
            // Whoever keeps the switch in mind looks at it again.
            let _ = unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("TraySettings").as_ptr() as isize)) };
        }
    };
    if yes {
        super::spawn("snap", act);
    } else {
        act();
    }
}
/// Is there still something of ours in the settings of Windows?
pub fn ours() -> bool {
    switch().was().is_some()
}
