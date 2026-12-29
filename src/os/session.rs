//! The ways to stop for now.
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::*;
use windows::Win32::System::Power::{IsPwrHibernateAllowed, SetSuspendState};
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Every user may shut the computer down, but a program has to say that it means to.
fn permit() {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).is_err() {
            return;
        }
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(None, w!("SeShutdownPrivilege"), &mut luid).is_ok() {
            let wish = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
            let _ = AdjustTokenPrivileges(token, false, Some(&wish), 0, None, None);
        }
        let _ = CloseHandle(token);
    }
}
/// Is the session locked just now? Windows tells of every change, but not how it is when somebody begins to listen.
pub fn locked() -> bool {
    use windows::Win32::System::RemoteDesktop::*;
    let (mut found, mut bytes) = (windows::core::PWSTR::null(), 0);
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut found, &mut bytes).is_err() || found.is_null() {
            return false;
        }
        let whole = bytes as usize >= size_of::<WTSINFOEXW>();
        let info = found.0 as *const WTSINFOEXW;
        let locked = whole && (*info).Level == 1 && (*info).Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(found.0 as _);
        locked
    }
}
pub fn lock() {
    let _ = unsafe { LockWorkStation() };
}
/// Returns when the computer has woken up again.
pub fn sleep() {
    permit();
    unsafe { SetSuspendState(false, false, false) };
}
/// Is there hibernation on this computer, and may it be used?
pub fn can_hibernate() -> bool {
    unsafe { IsPwrHibernateAllowed() }
}
/// Returns when the computer has woken up again, so not to be asked on the thread that draws.
pub fn hibernate() {
    super::spawn("hibernate", || {
        permit();
        unsafe { SetSuspendState(true, false, false) };
    });
}
/// Programs are asked to close, and those with something unsaved may say no.
pub fn sign_out() {
    let _ = unsafe { ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED) };
}
/// Has this window told Windows that it holds back the end of the session, as programs do while they save or wait for an answer?
/// Windows keeps the reason with the window, so asking waits for nobody.
pub fn holds_back(window: isize) -> bool {
    let mut n = 0;
    unsafe { ShutdownBlockReasonQuery(super::hwnd(window), None, &mut n) }.is_ok() && n > 0
}
/// Programs with something unsaved are asked, and may say no.
fn end(how: SHUTDOWN_FLAGS) {
    permit();
    let _ = unsafe { InitiateShutdownW(None, None, 0, how, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED) };
}
pub fn restart() {
    end(SHUTDOWN_RESTART);
}
pub fn shut_down() {
    end(SHUTDOWN_POWEROFF | SHUTDOWN_HYBRID);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// Another process has to be able to read it, so this starts itself once more to ask. The window is never shown.
    #[test]
    fn a_reason_is_read_from_another_process() {
        const ASK: &str = "SUAVE_TEST_WINDOW";
        if let Some(h) = std::env::var(ASK).ok().and_then(|h| h.parse().ok()) {
            println!("held:{}", holds_back(h));
            return;
        }
        let w: HWND = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_OVERLAPPED, 0, 0, 0, 0, None, None, None, None) }.unwrap();
        let other = |expect: &str| {
            let me = std::env::current_exe().unwrap();
            let out = std::process::Command::new(me)
                .args(["--exact", "os::session::tests::a_reason_is_read_from_another_process", "--nocapture"])
                .env(ASK, (w.0 as isize).to_string())
                .output()
                .unwrap();
            assert!(String::from_utf8_lossy(&out.stdout).contains(expect), "{}", String::from_utf8_lossy(&out.stdout));
        };
        other("held:false");
        unsafe { ShutdownBlockReasonCreate(w, &HSTRING::from("Suave tries this")) }.unwrap();
        other("held:true");
        unsafe {
            let _ = ShutdownBlockReasonDestroy(w);
            let _ = DestroyWindow(w);
        }
    }
}
