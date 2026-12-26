//! Small habits: of the country, of this person, of this computer.
use super::reg::{self, Root};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Power::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const COUNTRY: &str = r"Control Panel\International";
const LOOK: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Does the clock count to 24?
pub fn clock24() -> bool {
    reg::text(Root::User, COUNTRY, "iTime").is_some_and(|v| v == "1")
}
/// Does the week begin on Monday, and not on Sunday?
pub fn monday() -> bool {
    reg::text(Root::User, COUNTRY, "iFirstDayOfWeek").is_none_or(|v| v != "6")
}
/// Windows and the programs that ask it become dark or light.
pub fn set_dark(on: bool) {
    for name in ["SystemUsesLightTheme", "AppsUseLightTheme"] {
        let _ = reg::set_number(LOOK, name, u32::from(!on));
    }
    // Every program has to answer this one, and some are slow to.
    super::spawn("dark", || {
        let what = w!("ImmersiveColorSet");
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 400, None) };
    });
}
/// Keep the screen from going dark. It counts for as long as the thread lives that asked.
pub fn stay_awake(on: bool) {
    let how = if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    unsafe { SetThreadExecutionState(how) };
}
