//! The bar of snap layouts that Windows lets down from the upper edge while a window is dragged there. Under a bar of ours only its lower
//! lip would be seen, and while windows tile it would only take them out of their places. So then it is turned off, by the switch Windows has for it in its own settings, and what that was
//! before is written down first, as for the banners.
use super::toast::Switch;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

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
            let yes = WISH.load(SeqCst);
            match yes {
                true if was != Some(0) => _ = s.put_away(),
                true => (),
                false => s.bring_back(),
            }
            // Off already is told once more: it may have been off since yesterday, and Explorer was busy when it heard of it.
            yes || s.now() != was
        };
        if changed {
            tell(if yes { Duration::from_secs(3) } else { Duration::from_millis(500) });
        }
    };
    // Never from the thread that draws: our own windows are told as well.
    if yes {
        super::spawn("snap", act);
    } else {
        let _ = std::thread::Builder::new().name("snap".into()).spawn(act).map(|t| t.join());
    }
}
/// Explorer keeps the switch in mind, and looks at it again when it is told. Words can only be sent along by waiting for each window. This goes
/// to its own ones and nobody else's, so there is time to wait for a busy one; `most` for all of them together.
fn tell(most: Duration) {
    let begun = Instant::now();
    let words = LPARAM(w!("TraySettings").as_ptr() as isize);
    for h in super::taskbar::windows_of_explorer() {
        let left = most.saturating_sub(begun.elapsed()).as_millis() as u32;
        if left == 0 {
            return;
        }
        let _ = unsafe { SendMessageTimeoutW(h, WM_SETTINGCHANGE, WPARAM(0), words, SMTO_ABORTIFHUNG, left.min(1000), None) };
    }
}
/// Is there still something of ours in the settings of Windows?
pub fn ours() -> bool {
    switch().was().is_some()
}
