//! The part of Explorer that paints the wallpaper. Windows allows every program 10,000 drawing objects, and there are versions of Windows whose
//! Explorer keeps a few for every window and tab that was ever opened. After many hours there are none left: the wallpaper turns black and menus
//! stay empty. Nobody but Explorer can give them back, by beginning anew. So we look now and then, and say so before it is full. It only ends
//! when somebody asks for it: folder windows may be in the same process.
use super::reg::{self, Root};
use std::time::{Duration, Instant};
use windows::core::{w, Owned, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_OBJECT_0};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How much of what is allowed may be in use before something is said.
const FULL: f32 = 0.9;
/// What Windows allows if nobody has changed it.
const USUAL: u32 = 10_000;
const QUOTAS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Windows";

fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
/// The process of the desktop, if it is Explorer's.
fn desktop() -> Option<u32> {
    Some(pid(unsafe { FindWindowW(w!("Progman"), None) }.ok()?)).filter(|p| *p != 0)
}
fn part(used: [u32; 2], allowed: [Option<u32>; 2]) -> f32 {
    let one = |k: usize| used[k] as f32 / allowed[k].filter(|q| *q >= 256).unwrap_or(USUAL) as f32;
    one(0).max(one(1))
}
/// The Explorer that has nearly no room left for drawing. Takes some µs.
pub fn full() -> Option<u32> {
    let p = desktop()?;
    let used = unsafe {
        let h = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p).ok()?);
        [GetGuiResources(*h, GR_GDIOBJECTS), GetGuiResources(*h, GR_USEROBJECTS)]
    };
    let allowed = ["GDIProcessHandleQuota", "USERProcessHandleQuota"].map(|n| reg::number(Root::Machine, QUOTAS, n));
    (part(used, allowed) >= FULL).then_some(p)
}
/// Is it copying, moving or deleting something right now? That would stop in the middle.
fn at_work(p: u32) -> bool {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        let (p, found) = unsafe { &mut *(l.0 as *mut (u32, bool)) };
        let mut name = [0u16; 40];
        let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
        // The window of a copy.
        if &name[..n] == unsafe { w!("OperationStatusWindow").as_wide() } && pid(h) == *p && unsafe { IsWindowVisible(h) }.as_bool() {
            *found = true;
        }
        (!*found).into()
    }
    let mut what = (p, false);
    let _ = unsafe { EnumWindows(Some(one), LPARAM(&mut what as *mut _ as isize)) };
    what.1
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    Anew,
    /// It is copying files. Nothing was done.
    AtWork,
    Failed,
}
/// End it and have a new one, which Windows starts by itself. Takes some seconds.
pub fn anew() -> Done {
    let Some(old) = desktop() else { return Done::Failed };
    if at_work(old) {
        return Done::AtWork;
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, old).map(|h| Owned::new(h)) else { return Done::Failed };
        // With any other number than 0 Windows takes it for a fall, and starts it again.
        if TerminateProcess(*h, 1).is_err() || WaitForSingleObject(*h, 5000) != WAIT_OBJECT_0 {
            return Done::Failed;
        }
    }
    let wait = |s: u64| {
        let until = Instant::now() + Duration::from_secs(s);
        while Instant::now() < until {
            if desktop().is_some_and(|p| p != old) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    };
    // Where Windows was told not to do that, we do. Without a desktop it becomes the desktop, and does not open a folder.
    let there = wait(6) || super::open(&super::windows().join("explorer.exe").to_string_lossy()) && wait(10);
    if there {
        Done::Anew
    } else {
        Done::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_fuller_of_the_two_counts() {
        assert_eq!(part([9997, 8001], [Some(10_000), Some(10_000)]), 0.9997);
        assert_eq!(part([100, 9500], [Some(10_000), Some(10_000)]), 0.95);
        // Somebody allows more, and a number that makes no sense is not taken.
        assert_eq!(part([9997, 100], [Some(20_000), None]), 9997.0 / 20_000.0);
        assert_eq!(part([5000, 0], [Some(0), None]), 0.5);
    }
    #[test]
    fn nobody_is_at_work_in_a_process_that_is_not_there() {
        assert!(!at_work(u32::MAX));
    }
    #[test]
    #[ignore = "looks at the Explorer of this computer"]
    fn how_full_it_is() {
        println!("{:?} {:?}", desktop(), full());
    }
}
