//! A bar and a dock on every screen. Each screen has a head: a whole shell on a thread of its own, with its own windows, its own pictures and
//! its own beat, so that a fast screen never waits for a slow one. The first one is that of the main screen, and it leads: the keys, the
//! notification area, the tiles, the windows of other programs and whatever is written down are its business alone. The others are told what
//! it hears, and may ask the same services.
use super::*;
use crate::prefs::Screens;
use crate::sys::{Shared, LEADS};

/// Who another head is: its screen, by the number Windows has for it, whom it can ask, and the settings as they are now.
pub struct Beside {
    pub screen: u32,
    pub shared: Shared,
    pub prefs: Prefs,
}
/// How long the one that leads waits for the others, which have begun to go at the same time. The installer gives all of us two seconds.
const PARTING: Duration = Duration::from_millis(400);

/// When the others begin: a moment after the one that leads, which is to be seen first. After a fall that is much later: if it was one of them
/// that fell, the main screen keeps its bar.
pub(super) fn patience() -> Duration {
    let fell = std::env::args().any(|a| a == crate::os::taskbar::WATCHED);
    if fell {
        Duration::from_secs(120)
    } else {
        Duration::from_millis(60)
    }
}

/// The screen of a head: the main one for the first, and for the others the one with this number, unless that is the main one by now.
pub(super) fn own_screen(beside: Option<u32>) -> Option<Screen> {
    let mut all = os::screens().into_iter();
    match beside {
        None => all.next(),
        Some(n) => all.skip(1).find(|s| os::screen_number(s.id) == n),
    }
}
/// A tour has one head, unless it is there to try several. Then it also keeps lists of its own, in the folder it was given.
pub(super) fn tried() -> bool {
    cfg!(feature = "tour") && ["SUAVE_HEADS", "SUAVE_HOME"].iter().all(|v| std::env::var_os(v).is_some())
}
/// Which of these are to come and which to go.
fn changes(there: &[u32], wanted: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let not_in = |a: &[u32], b: &[u32]| a.iter().filter(|n| !b.contains(n)).copied().collect();
    (not_in(wanted, there), not_in(there, wanted))
}
/// The life of another head.
fn live(b: Beside, whole: bool, room: bool, discreet: bool) -> Result<()> {
    win::go_first();
    crate::gfx::wake();
    unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED)? };
    let ears = win::begin_beside()?;
    let (screen, heads) = (b.screen, b.shared.heads.clone());
    let (link, post) = heads.join(screen, ears);
    let shell = Shell::new(link, whole, room, discreet, Some(b));
    if let Ok(mut s) = shell {
        // Now there is somebody to hear how everything stands.
        heads.one(LEADS, Msg::Joined(screen));
        crate::draw(&mut s, &post, &mut None);
        s.go_apart();
    }
    heads.leave(screen);
    win::destroy(ears);
    // In this order, and before the thread ends: what Windows would take apart then, it does while nobody else can begin or end a thread.
    crate::glass::end();
    win::end();
    Ok(())
}

impl Shell {
    /// Is this the one of the main screen? What there may be only one of is up to it.
    pub fn leads(&self) -> bool {
        self.beside.is_none()
    }
    /// A head for every screen that is to have one, and none where there is no screen any more.
    pub(crate) fn heads_now(&mut self) {
        if !self.leads() || self.leaving.is_some() || self.quit {
            return;
        }
        // One whose screen is gone has ended by itself.
        self.heads.retain(|h| !h.1.is_finished());
        let wanted: Vec<u32> = match self.prefs.screens {
            Screens::Every if self.many && (!self.discreet || tried()) => os::screens().iter().skip(1).map(|s| os::screen_number(s.id)).collect(),
            _ => vec![],
        };
        let there: Vec<u32> = self.heads.iter().map(|h| h.0).collect();
        let (come, go) = changes(&there, &wanted);
        for n in go {
            self.sys.heads().one(n, Msg::Leave);
        }
        for screen in come {
            let b = Beside { screen, shared: self.sys.shared(), prefs: self.prefs.clone() };
            let (whole, room, discreet) = (self.whole.on, self.room, self.discreet);
            let made = std::thread::Builder::new().name(format!("screen {screen}")).spawn(move || _ = live(b, whole, room, discreet));
            self.heads.extend(made.ok().map(|t| (screen, t)));
        }
    }
    /// What another one that has just come would have heard if it had been here.
    pub(super) fn greet(&self, screen: u32) {
        let to = |m| _ = self.sys.heads().one(screen, m);
        if self.told.0 {
            to(Msg::Pins(self.own_pins()));
            to(Msg::Apps(self.apps.clone()));
        }
        to(Msg::Paper(self.paper.clone(), None));
        to(Msg::Tone(self.hue, self.strength));
        to(Msg::Sound(self.sound.clone()));
        to(Msg::Net(self.net.clone()));
        to(Msg::Track(self.track.clone()));
        to(Msg::Tray(self.whole.tray.clone()));
        to(Msg::Toast(crate::os::toast::Event::All(self.whole.news.clone())));
        to(Msg::Clocks(self.planner.timer, self.planner.watch.clone()));
        to(Msg::Awake(self.awake));
        if let Some(d) = &self.links {
            to(Msg::Desks(d.clone()));
        }
    }
    /// Everybody else goes as well, and is waited for: with them goes the room they keep. Before anything is given back.
    pub fn heads_gone(&mut self) {
        if self.handed && crate::relay::under_way() {
            // Somebody else is there in a moment. Until then everything stays as it is, and we all go at once.
            return;
        }
        self.sys.tell_others(Msg::Leave);
        let begun = Instant::now();
        while self.heads.iter().any(|h| !h.1.is_finished()) && begun.elapsed() < PARTING {
            // They may need an answer of ours, and Windows does while room is given back.
            win::pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.heads.iter().any(|h| !h.1.is_finished()) {
            os::edge::give_all();
        }
        self.heads.clear();
    }
    /// The end of another head: only what is its own is given back.
    fn go_apart(&mut self) {
        self.over = None;
        self.bud_dark();
        self.planner_close();
        self.diary_close();
        self.sys.rest();
        win::also(None);
        (self.edge, self.edge_dock) = (None, None);
        win::destroy(self.show);
        win::destroy(self.input);
    }
    /// The head of the screen somebody is at: that of the window in front, or of the pointer while that is nobody's. None if it is the one
    /// that leads.
    pub(super) fn elsewhere(&self) -> Option<u32> {
        let front = window::front();
        let on = if window::own(front) || window::worked_in(front) { os::screen_of(front) } else { os::screen_below(win::pointer()) };
        self.head_of(on)
    }
    /// The other head that has this screen.
    pub(super) fn head_of(&self, screen: isize) -> Option<u32> {
        let n = os::screen_number(screen);
        self.sys.heads().there().into_iter().find(|h| *h != LEADS && *h == n)
    }
    /// Is somebody at this screen just now?
    pub(super) fn attended(&self) -> bool {
        self.elsewhere() == self.beside
    }
    /// Where a key belongs that opens or shows something: at the screen somebody is at. None: here.
    pub(crate) fn routed(&mut self, k: &Key) -> Option<u32> {
        if !self.leads() || self.heads.is_empty() {
            return None;
        }
        match k {
            Key::Win | Key::Search | Key::Quick | Key::News | Key::Sheet | Key::Menu | Key::Louder | Key::Quieter | Key::Mute => self.elsewhere(),
            // From the first Tab to the last it is the same one.
            Key::Next | Key::Back if self.switching.is_none() && self.whole.switch.is_none() => {
                self.switching = self.elsewhere();
                self.switching
            }
            Key::Next | Key::Back | Key::Step(..) | Key::Close => self.switching,
            Key::Choose | Key::Cancel => self.switching.take(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heads_come_and_go_with_their_screens() {
        assert_eq!(changes(&[], &[2, 3]), (vec![2, 3], vec![]));
        assert_eq!(changes(&[2, 3], &[3]), (vec![], vec![2]));
        assert_eq!(changes(&[2], &[3]), (vec![3], vec![2]));
        assert_eq!(changes(&[2], &[2]), (vec![], vec![]));
    }
}
