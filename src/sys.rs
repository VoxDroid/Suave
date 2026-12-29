//! Everything that is asked on other threads, and the one line on which the answers come back.
use crate::base::colour::{dominant, Colour};
use crate::desk::shift::Move;
use crate::desk::Desks;
use crate::newer::Step;
use crate::os::picture::{self, Picture};
use crate::os::{apps, asked, files, jump, keys, light, media, net, paper, pick, session, sound, spawn, toast, tongue, tray, window, Post};
use crate::{ear, win};
use std::cell::Cell;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub enum Msg {
    Windows(window::Change),
    Apps(apps::Catalogue),
    Icon(String, Option<Picture>),
    Sound(sound::Sound),
    Track(Option<media::Track>),
    Net(net::Net),
    Light(Option<f32>),
    /// The wallpaper: its file, and the colour that stands for it.
    Paper(String, Option<Colour>),
    /// One of the wallpapers to choose from.
    Choice(String, Picture),
    /// Found files, and the number of the search they belong to.
    Files(u64, Vec<files::File>),
    Bands([f32; ear::BANDS]),
    /// The connection to the desktops, once it is there.
    Desks(Desks),
    Tray(Vec<tray::Icon>),
    Toast(toast::Event),
    /// The recent files of an app, for the menu of the dock.
    Jumps(String, Vec<jump::Jump>),
    Key(keys::Key),
    /// Windows go to their tiles, and whoever moves them waits to hear that their pictures are up.
    Shift(isize, Vec<Move>, std::sync::mpsc::Sender<bool>),
    /// A window is to be minimised.
    Small(isize),
    /// How the look for a newer version goes, and whether nobody had asked for it just now.
    Update(Step, bool),
    /// The to-do list as it stands in its file; nothing if it could not be read just now.
    Notes(Option<String>),
    /// What the loupe found.
    Picked(pick::Picked),
    /// The events, the calendars of others and how far reminders have been seen to, as they are on the disk.
    Diary(Box<crate::agenda::Found>),
    /// agenda.txt could not be written, or somebody else has changed it.
    Unwritten,
    /// What an address gave for its calendar.
    Fetched(Box<crate::agenda::Fetched>),
    /// The time zones to choose from.
    Zones(Vec<crate::os::zones::Choice>),
    /// The file that was chosen for a calendar, or none.
    Chosen(Option<String>),
    /// Whether this computer can hibernate.
    Hibernate(bool),
    /// What `suave --pin` has left to be pinned.
    Asked(Vec<String>),
    /// The endings of files that are carried, and the apps from the Store that open all of them.
    Openers(Vec<String>, Vec<String>),
    /// The keyboard layouts, with their names.
    Tongues(Vec<tongue::Tongue>),
}

/// The way back to the thread that draws.
#[derive(Clone)]
pub struct Link {
    to: Sender<Msg>,
    ears: isize,
}
impl Link {
    pub fn new(ears: isize) -> (Link, Receiver<Msg>) {
        let (to, from) = channel();
        (Link { to, ears }, from)
    }
    pub fn tell(&self, m: Msg) {
        if self.to.send(m).is_ok() {
            win::wake(self.ears);
        }
    }
    /// For those who only know what they found, not what it is for.
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = self.clone();
        Arc::new(move |found| me.tell(wrap(found)))
    }
    /// Do something slow elsewhere and hear about it.
    fn later(&self, name: &str, work: impl FnOnce(&Link) + Send + 'static) {
        let me = self.clone();
        spawn(name, move || work(&me));
    }
}

/// The to-do list: a small file that can be read and written by hand.
fn list_file() -> std::path::PathBuf {
    crate::os::home().join("todo.txt")
}
/// Far more than the list is meant to hold; a file that is larger is left alone.
const LIST_MOST: u64 = 64 << 10;
/// The list in a file.
fn read_list_from(file: &std::path::Path) -> Option<String> {
    read_text(file, LIST_MOST)
}
/// Far more than the events one has of one's own; a file that is larger is left alone.
pub const AGENDA_MOST: u64 = 256 << 10;
/// Such a file: empty where there is none yet, and nothing if it cannot be read whole.
pub fn read_text(file: &std::path::Path, most: u64) -> Option<String> {
    let f = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) => return (e.kind() == std::io::ErrorKind::NotFound).then(String::new),
    };
    let mut text = String::new();
    f.take(most + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= most).then_some(text)
}
/// The writings of the list. Which one was begun last, so that a slow one never puts back what was before, and which one has
/// arrived.
struct Writings {
    asked: AtomicU32,
    begun: Mutex<u32>,
    done: AtomicU32,
    /// What the file said when it was read or written last, where that matters.
    disk: Mutex<String>,
}
impl Writings {
    const fn new() -> Writings {
        Writings { asked: AtomicU32::new(0), begun: Mutex::new(0), done: AtomicU32::new(0), disk: Mutex::new(String::new()) }
    }
}
static WRITING: Writings = Writings::new();
/// The events and the list of calendars are written the same way.
static AGENDA: Writings = Writings::new();
static CALENDARS: Writings = Writings::new();
fn agenda_file() -> std::path::PathBuf {
    crate::os::home().join("agenda.txt")
}
pub fn write_agenda_now(text: &str) {
    AGENDA.put_over(&agenda_file(), AGENDA.next(), text);
}
/// What agenda.txt says, nothing if it cannot be read, and what it said the last time it was read or written.
pub fn read_agenda() -> (Option<String>, String) {
    AGENDA.look(&agenda_file(), AGENDA_MOST)
}
pub fn agenda_disk() -> String {
    AGENDA.disk.lock().map(|d| d.clone()).unwrap_or_default()
}
/// What was read is taken over: from here on the file is known to say this.
pub fn agenda_is(text: &str) {
    if let Ok(mut d) = AGENDA.disk.lock() {
        text.clone_into(&mut d);
    }
}
pub fn write_calendars_now(text: &str) {
    CALENDARS.put(&crate::os::home().join("calendars.txt"), CALENDARS.next(), text);
}
pub fn calendars_settled() -> bool {
    CALENDARS.settled()
}
pub fn agenda_settled() -> bool {
    AGENDA.settled()
}
/// How often the list of calendars has been written, if the last writing has arrived. A reading that began at another count
/// is older than what is in memory.
pub fn calendars_stamp() -> Option<u32> {
    CALENDARS.settled().then(|| CALENDARS.asked.load(SeqCst))
}
impl Writings {
    fn next(&self) -> u32 {
        self.asked.fetch_add(1, SeqCst) + 1
    }
    /// The old file stays until the new one is complete.
    fn put(&self, file: &std::path::Path, n: u32, text: &str) {
        let Ok(mut last) = self.begun.lock() else { return };
        if n < *last {
            return;
        }
        *last = n;
        let new = file.with_extension("new");
        // On the disk before it takes the name, or a power cut could leave an empty list.
        let written = || {
            std::fs::create_dir_all(file.parent().unwrap_or(file))?;
            let mut f = std::fs::File::create(&new)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&new, file)
        };
        if written().is_ok() {
            self.done.store(n, SeqCst);
        }
    }
    /// The same, unless somebody else has changed the file since it was read or written here last: then it is left as it is, for it has
    /// to be read first. Says whether the file says `text` now.
    fn put_over(&self, file: &std::path::Path, n: u32, text: &str) -> bool {
        {
            let Ok(_no_other) = self.begun.lock() else { return false };
            let ours = match std::fs::read_to_string(file) {
                Ok(now) => now == text || self.disk.lock().is_ok_and(|d| *d == now),
                Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            };
            if !ours {
                return false;
            }
        }
        self.put(file, n, text);
        let there = self.done.load(SeqCst) >= n;
        if self.done.load(SeqCst) == n {
            if let Ok(mut d) = self.disk.lock() {
                text.clone_into(&mut d);
            }
        }
        there
    }
    /// Read it while nothing is being written.
    fn look(&self, file: &std::path::Path, most: u64) -> (Option<String>, String) {
        let _no_other = self.begun.lock();
        (read_text(file, most), self.disk.lock().map(|d| d.clone()).unwrap_or_default())
    }
    fn settled(&self) -> bool {
        self.done.load(SeqCst) == self.asked.load(SeqCst)
    }
}
pub fn write_list_now(text: &str) {
    WRITING.put(&list_file(), WRITING.next(), text);
}
/// Does the file say what was written last? Not while a writing is under way, nor after one that failed.
pub fn list_settled() -> bool {
    WRITING.settled()
}

/// How many icons are fetched at the same time. The first start needs a few dozen, and most of the time is spent waiting for the disk.
const HANDS: usize = 3;
/// Two letters typed faster than this are one question.
const PAUSE: Duration = Duration::from_millis(60);

pub struct Services {
    pub sound: Sender<sound::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub light: Sender<light::Cmd>,
    pub toast: Sender<toast::Cmd>,
    icons: Sender<(String, i32)>,
    questions: Sender<(u64, String)>,
    /// Are the rings in the bar? Then the shell asks about the load itself, while they can be seen.
    pulse: Cell<bool>,
    link: Link,
    discreet: bool,
}
/// How many seconds to wait after each time Windows did not say anything about its desktops: two minutes in all, and then never again.
const PATIENCE: [u64; 9] = [1, 2, 3, 5, 9, 15, 25, 30, 30];
impl Services {
    /// `whole`: the notification area is ours as well.
    pub fn start(link: Link, whole: bool, discreet: bool) -> Services {
        window::watch(link.post(Msg::Windows));
        link.later("apps", |l| {
            l.tell(Msg::Apps(apps::load()));
            let me = l.clone();
            apps::watch(Arc::new(move |()| me.tell(Msg::Apps(apps::load()))));
        });
        link.later("desks", |l| {
            // Right after a sign-in Explorer may not answer yet. Asked only once, Win+Tab would be that of Windows until the next start.
            for pause in PATIENCE {
                if let Some(d) = Desks::connect() {
                    return l.tell(Msg::Desks(d));
                }
                std::thread::sleep(Duration::from_secs(pause));
            }
        });
        let (icons, wanted) = channel::<(String, i32)>();
        let wanted = Arc::new(Mutex::new(wanted));
        for _ in 0..HANDS {
            let wanted = wanted.clone();
            link.later("icons", move |l| {
                while let Some((id, px)) = wanted.lock().ok().and_then(|w| w.recv().ok()) {
                    let p = apps::icon(&id, px);
                    l.tell(Msg::Icon(id, p));
                }
            });
        }
        let (questions, asked) = channel::<(u64, String)>();
        link.later("files", move |l| {
            while let Ok(mut q) = asked.recv() {
                while let Ok(newer) = asked.recv_timeout(PAUSE) {
                    q = newer;
                }
                l.tell(Msg::Files(q.0, files::search(&q.1, 4)));
            }
        });
        let me = Services {
            sound: sound::start(link.post(Msg::Sound)),
            // A tour brings its own music, and nobody's notifications are shown on it.
            media: if discreet { channel().0 } else { media::start(link.post(Msg::Track)) },
            net: net::start(link.post(Msg::Net)),
            light: light::start(link.post(Msg::Light)),
            toast: if discreet { channel().0 } else { toast::start(link.post(Msg::Toast)) },
            icons,
            questions,
            pulse: Cell::new(false),
            link,
            discreet,
        };
        if whole {
            tray::start(me.link.post(Msg::Tray));
            toast::banners(false);
        }
        let _ = me.light.send(light::Cmd::Look);
        me.look_at_paper();
        me
    }
    pub fn read_list(&self) {
        // One that cannot be read is left alone: nothing is written over it until a read has worked.
        self.link.later("notes", |l| l.tell(Msg::Notes(read_list_from(&list_file()))));
    }
    pub fn write_list(&self, text: String) {
        let n = WRITING.next();
        self.link.later("notes", move |_| WRITING.put(&list_file(), n, &text));
    }
    /// Look for what was left to be pinned. Never on a tour: nothing of it is written down.
    pub fn asked(&self) {
        if !self.discreet {
            self.link.later("asked", |l| l.tell(Msg::Asked(asked::waiting())));
        }
    }
    /// Which apps from the Store open files with these endings.
    pub fn openers(&self, endings: Vec<String>) {
        self.link.later("openers", move |l| {
            let found = apps::openers(&endings);
            l.tell(Msg::Openers(endings, found));
        });
    }
    pub fn write_agenda(&self, text: String) {
        let n = AGENDA.next();
        self.link.later("calendar", move |l| {
            if !AGENDA.put_over(&agenda_file(), n, &text) {
                l.tell(Msg::Unwritten);
            }
        });
    }
    pub fn write_calendars(&self, text: String) {
        let n = CALENDARS.next();
        self.link.later("calendar", move |_| CALENDARS.put(&crate::os::home().join("calendars.txt"), n, &text));
    }
    /// Something slow of the calendar's, that answers with a message.
    pub fn later_message(&self, name: &str, work: impl FnOnce() -> Msg + Send + 'static) {
        self.link.later(name, move |l| l.tell(work()));
    }
    /// The window of Windows to choose a calendar file with.
    pub fn choose_calendar(&self) {
        let link = self.link.clone();
        crate::os::feeds::choose(move |found| link.tell(Msg::Chosen(found)));
    }
    pub fn ask_hibernate(&self) {
        self.link.later("power", |l| l.tell(Msg::Hibernate(session::can_hibernate())));
    }
    /// Their names are in the registry, under many others.
    pub fn name_tongues(&self, ids: Vec<u32>) {
        self.link.later("tongues", move |l| l.tell(Msg::Tongues(ids.into_iter().map(tongue::describe).collect())));
    }
    /// Let the loupe loose; it says what it found.
    pub fn pick(&self, colours: pick::Colours) {
        if !self.discreet {
            pick::start(colours, self.link.post(Msg::Picked));
        }
    }
    /// Ask or fetch from GitHub, on a thread that ends with it. Never on a tour.
    pub fn update(&self, work: impl FnOnce(&Link) + Send + 'static) {
        if !self.discreet {
            self.link.later("update", work);
        }
    }
    /// Never on a tour: what somebody had open lately is nobody's business.
    pub fn jumps(&self, app: &str) {
        if !self.discreet {
            let app = app.to_owned();
            self.link.later("jumps", move |l| {
                let found = jump::recent(&app, 6);
                l.tell(Msg::Jumps(app, found));
            });
        }
    }
    pub fn icon(&self, id: &str, px: i32) {
        let _ = self.icons.send((id.to_owned(), px));
    }
    pub fn find(&self, n: u64, q: &str) {
        let _ = self.questions.send((n, q.to_owned()));
    }
    /// How those who tile say that windows go somewhere, and hear that it can be seen.
    pub fn shift(&self) -> crate::os::Post<(isize, Vec<Move>, std::sync::mpsc::Sender<bool>)> {
        self.link.post(|(on, moves, up)| Msg::Shift(on, moves, up))
    }
    pub fn small(&self) -> crate::os::Post<isize> {
        self.link.post(Msg::Small)
    }
    pub fn take_keys(&self, what: keys::Take) {
        keys::take(what, self.link.post(Msg::Key));
    }
    pub fn measure(&self, on: bool) {
        self.pulse.set(on);
    }
    pub fn measuring(&self) -> bool {
        self.pulse.get()
    }
    pub fn listen(&self, on: bool) {
        if on && !self.discreet {
            ear::listen(self.link.post(Msg::Bands));
        } else {
            ear::stop();
        }
    }
    pub fn look_at_paper(&self) {
        self.link.later("paper", |l| {
            // Small is enough for a colour.
            let p = paper::render(160, 90);
            l.tell(Msg::Paper(paper::file().unwrap_or_default(), dominant(&p.bgra)));
        });
    }
    pub fn set_paper(&self, file: &str) {
        let file = file.to_owned();
        self.link.later("paper", move |l| {
            // Windows takes its time to fade from one to the other. The colours do not have to wait for it.
            let c = picture::load(&file, 160).and_then(|p| dominant(&p.bgra));
            l.tell(Msg::Paper(file.clone(), c));
            paper::set(&file);
        });
    }
    /// Small pictures of the wallpapers there are.
    pub fn choices(&self, most: usize) {
        self.link.later("papers", move |l| {
            for f in paper::choices(most) {
                if let Some(p) = picture::load(&f, 420) {
                    l.tell(Msg::Choice(f, p));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_somebody_else_has_changed_is_not_written_over() {
        let dir = std::env::temp_dir().join(format!("suave-test-over-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, w) = (dir.join("agenda.txt"), Writings::new());
        let says = || std::fs::read_to_string(&file).unwrap();
        // There is none yet, and then one of ours.
        assert!(w.put_over(&file, w.next(), "one"));
        assert!(w.put_over(&file, w.next(), "one two"));
        assert!(w.settled() && says() == "one two");
        // Changed by hand: it stays, and what was to be written waits.
        std::fs::write(&file, "one two by hand").unwrap();
        assert!(!w.put_over(&file, w.next(), "one two three"));
        assert!(!w.settled() && says() == "one two by hand");
        // Read, and what it says is known: now it can be.
        let (text, base) = w.look(&file, 1000);
        assert_eq!((text.as_deref(), base.as_str()), (Some("one two by hand"), "one two"));
        *w.disk.lock().unwrap() = text.unwrap();
        assert!(w.put_over(&file, w.next(), "one two by hand three"));
        assert!(w.settled() && says() == "one two by hand three");
        // A slow one that was begun before does no harm any more.
        assert!(w.put_over(&file, 1, "old") || says() == "one two by hand three");
        assert_eq!(says(), "one two by hand three");
        // Held by another program it cannot be replaced, and that is said.
        #[allow(clippy::suspicious_open_options)]
        let held = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 1).open(&file).unwrap();
        assert!(!w.put_over(&file, w.next(), "not now"));
        drop(held);
        assert!(!w.settled() && w.put_over(&file, w.next(), "now") && says() == "now");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_late_writing_never_puts_back_what_was_before() {
        let dir = std::env::temp_dir().join(format!("suave-test-list-{}", std::process::id()));
        let file = dir.join("todo.txt");
        let w = Writings { asked: AtomicU32::new(0), begun: Mutex::new(0), done: AtomicU32::new(0), disk: Mutex::new(String::new()) };
        let (one, two, three) = (w.next(), w.next(), w.next());
        w.put(&file, one, "first");
        assert!(!w.settled());
        w.put(&file, three, "third");
        w.put(&file, two, "second");
        assert!(w.settled());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "third");
        assert!(!file.with_extension("new").exists());
        assert_eq!(read_list_from(&file).as_deref(), Some("third"));
        assert_eq!(read_list_from(&dir.join("none.txt")).as_deref(), Some(""));
        std::fs::write(&file, "x".repeat(LIST_MOST as usize + 1)).unwrap();
        assert_eq!(read_list_from(&file), None);
        // One that cannot be written is not taken for written.
        let n = w.next();
        w.put(&file.join("no folder").join("todo.txt"), n, "lost");
        assert!(!w.settled());
        let n = w.next();
        w.put(&file, n, "again");
        assert!(w.settled());
        let _ = std::fs::remove_dir_all(dir);
    }
}
