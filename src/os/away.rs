//! Windows that have gone down so that the desktop is seen, and will come back. They are only minimised, which loses nothing: Windows keeps
//! where each stood, and whether it was maximised. Each carries a property that says who has put it down, so that they also come back when
//! we fall: whoever cleans up after us, or starts after us, brings them up.
use super::dress;
use super::window::{cloaked, every};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::WindowsAndMessaging::*;

const MARK: PCWSTR = w!("Suave.Away");

/// Which process has put it down; 0 for nobody.
fn marked(h: HWND) -> u32 {
    unsafe { GetPropW(h, MARK) }.0 as usize as u32
}
/// Has it been put down, and is it still? One that somebody has brought up since is nobody's business any more.
pub fn is(h: isize) -> bool {
    let h = super::hwnd(h);
    marked(h) != 0 && unsafe { IsIconic(h) }.as_bool()
}
/// Put it down, without giving anything else the keyboard. False: it takes no orders from us, and stays where it is.
pub fn put(h: isize) -> bool {
    let h = super::hwnd(h);
    unsafe {
        // Without the note it would be forgotten if we fell: then it is not touched. One that hangs would go down whenever it wakes, also
        // long after everybody has come back.
        if IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() || SetPropW(h, MARK, Some(HANDLE(std::process::id() as usize as _))).is_err() {
            return false;
        }
        // Not waited for: one that hangs would keep us.
        if ShowWindowAsync(h, SW_SHOWMINNOACTIVE).as_bool() {
            true
        } else {
            let _ = RemovePropW(h, MARK);
            false
        }
    }
}
/// How one comes back: as large as it was.
fn how(maximised: bool) -> SHOW_WINDOW_CMD {
    // Windows has no way to maximise without giving the keyboard.
    if maximised {
        SW_SHOWMAXIMIZED
    } else {
        SW_SHOWNOACTIVATE
    }
}
/// Bring it up again, as it was. Nothing happens to one that somebody else has brought up. The note stays until it is up, see `forget`:
/// whoever looks in between is not to take it for one that somebody has minimised.
pub fn back(h: isize) {
    let h = super::hwnd(h);
    unsafe {
        if marked(h) == 0 {
            return;
        }
        if IsIconic(h).as_bool() {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let large = GetWindowPlacement(h, &mut p).is_ok() && p.flags.contains(WPF_RESTORETOMAXIMIZED);
            let _ = ShowWindowAsync(h, how(large));
        } else {
            let _ = RemovePropW(h, MARK);
        }
    }
}
/// It is up: the note has done its work.
pub fn forget(h: isize) {
    let h = super::hwnd(h);
    if !unsafe { IsIconic(h) }.as_bool() {
        let _ = unsafe { RemovePropW(h, MARK) };
    }
}
fn among(all: Vec<HWND>, whose: impl Fn(u32) -> bool) -> Vec<isize> {
    all.into_iter().filter(|h| Some(marked(*h)).is_some_and(|m| m != 0 && whose(m))).map(super::id).collect()
}
/// Those that are down on the desktop that is shown, from the front to the back.
pub fn here() -> Vec<isize> {
    let us = std::process::id();
    among(every(), |who| who == us).into_iter().filter(|h| is(*h) && !cloaked(super::hwnd(*h))).collect()
}
/// Bring up what a Suave that is gone has put down, and with `ours` what this one has. From the back, so that the front one comes last and
/// lies above the others.
pub fn sweep(ours: bool) {
    let all = among(every(), |who| dress::mine(who, std::process::id(), dress::lives, ours));
    for h in all.into_iter().rev() {
        back(h);
        // Nobody will come to say that it is up.
        let _ = unsafe { RemovePropW(super::hwnd(h), MARK) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::over::tests::{pump, unseen};
    use crate::os::{hwnd, id};

    unsafe extern "system" fn plain(h: HWND, m: u32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    fn window(x: i32) -> isize {
        unsafe {
            let class = w!("Suave.Test.Away");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, ..Default::default() });
            id(CreateWindowExW(Default::default(), class, w!("test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, x, 60, 500, 400, None, None, None, None).unwrap())
        }
    }
    fn at(h: isize) -> (i32, i32, i32, i32, bool) {
        let mut r = Default::default();
        let _ = unsafe { GetWindowRect(hwnd(h), &mut r) };
        (r.left, r.top, r.right, r.bottom, unsafe { IsZoomed(hwnd(h)) }.as_bool())
    }
    fn order(of: &[isize]) -> Vec<isize> {
        every().into_iter().map(id).filter(|h| of.contains(h)).collect()
    }

    /// With the real Windows, on a desktop of its own that nobody sees.
    #[test]
    #[ignore = "speaks to the desktop"]
    fn windows_that_were_put_down_come_back_as_they_were() {
        unseen(w!("SuaveAwayTest"), on);
    }
    fn on(_: windows::Win32::Graphics::Direct3D11::ID3D11Device) {
        let all = [window(20), window(120), window(220)];
        let _ = unsafe { ShowWindow(hwnd(all[1]), SW_MAXIMIZE) };
        pump(100);
        for h in [all[0], all[1], all[2]] {
            let _ = unsafe { SetWindowPos(hwnd(h), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
        }
        pump(100);
        let (stood, lay) = (all.map(at), order(&all));
        assert!(stood[1].4, "maximised");
        for h in lay.clone() {
            assert!(put(h));
        }
        pump(200);
        assert!(all.iter().all(|h| is(*h)));
        assert!(!put(all[0]), "it is down already");
        assert_eq!(here(), lay, "from the front to the back");
        // Those of a Suave that lives are left in peace by one that cleans up after another.
        sweep(false);
        pump(100);
        assert!(all.iter().all(|h| is(*h)));
        sweep(true);
        pump(300);
        assert!(all.iter().all(|h| !is(*h) && marked(hwnd(*h)) == 0));
        assert_eq!(all.map(at), stood, "where and how large they were");
        assert_eq!(order(&all), lay, "and which lies over which");
        // One that somebody has brought up by hand is left as it is.
        assert!(put(all[0]));
        pump(100);
        let _ = unsafe { ShowWindow(hwnd(all[0]), SW_RESTORE) };
        pump(100);
        assert!(!is(all[0]));
        back(all[0]);
        // On the way up the note stays, and goes once it is there.
        assert!(put(all[1]));
        pump(100);
        back(all[1]);
        assert_ne!(marked(hwnd(all[1])), 0);
        pump(200);
        forget(all[1]);
        assert_eq!((marked(hwnd(all[1])), at(all[1])), (0, stood[1]));
        assert_eq!((marked(hwnd(all[0])), at(all[0])), (0, stood[0]));
        // Nobody is there: a note of a process that is gone.
        assert!(put(all[2]));
        pump(100);
        let _ = unsafe { SetPropW(hwnd(all[2]), MARK, Some(HANDLE((u32::MAX - 3) as usize as _))) };
        sweep(false);
        pump(200);
        assert_eq!((is(all[2]), at(all[2])), (false, stood[2]));
        for h in all {
            let _ = unsafe { DestroyWindow(hwnd(h)) };
        }
    }
}
