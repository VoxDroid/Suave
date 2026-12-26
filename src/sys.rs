//! Everything that is asked on other threads, and the one line on which the answers come back.
use crate::base::colour::{dominant, Colour};
use crate::desk::Desks;
use crate::newer::Step;
use crate::os::picture::{self, Picture};
use crate::os::{apps, files, jump, keys, light, load, media, net, paper, sound, spawn, toast, tray, window, Post};
use crate::{ear, win};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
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
    /// How busy the processors are and how full the memory is.
    Load(f32, f32),
    /// The connection to the desktops, once it is there.
    Desks(Desks),
    Tray(Vec<tray::Icon>),
    Toast(toast::Event),
    /// The recent files of an app, for the menu of the dock.
    Jumps(String, Vec<jump::Jump>),
    Key(keys::Key),
    /// How the look for a newer version goes, and whether nobody had asked for it just now.
    Update(Step, bool),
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

/// How many icons are fetched at the same time. The first start needs a few dozen, and most of the time is spent waiting for the disk.
const HANDS: usize = 3;
/// Two letters typed faster than this are one question.
const PAUSE: Duration = Duration::from_millis(60);
const PULSE: Duration = Duration::from_secs(2);

pub struct Services {
    pub sound: Sender<sound::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub light: Sender<light::Cmd>,
    pub toast: Sender<toast::Cmd>,
    icons: Sender<(String, i32)>,
    questions: Sender<(u64, String)>,
    pulse: Sender<bool>,
    link: Link,
    discreet: bool,
}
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
            if let Some(d) = Desks::connect() {
                l.tell(Msg::Desks(d));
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
        let (pulse, wish) = channel::<bool>();
        link.later("load", move |l| {
            let mut meter = load::Meter::default();
            while let Ok(on) = wish.recv() {
                let mut on = on;
                while on {
                    let (cpu, memory) = meter.sample();
                    // In steps that can be seen. A shell that draws for a thousandth keeps the computer busy itself.
                    let step = |v: f32| (v * 40.0).round() / 40.0;
                    l.tell(Msg::Load(step(cpu), step(memory)));
                    match wish.recv_timeout(PULSE) {
                        Ok(v) => on = v,
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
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
            pulse,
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
    pub fn take_keys(&self, what: keys::Take) {
        keys::take(what, self.link.post(Msg::Key));
    }
    pub fn measure(&self, on: bool) {
        let _ = self.pulse.send(on);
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
