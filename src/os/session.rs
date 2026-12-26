//! The ways to stop for now.
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::*;
use windows::Win32::System::Power::SetSuspendState;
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
pub fn lock() {
    let _ = unsafe { LockWorkStation() };
}
/// Returns when the computer has woken up again.
pub fn sleep() {
    permit();
    unsafe { SetSuspendState(false, false, false) };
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
