//! Looking for a newer version and updating to it, from the About page. Only on a click, or once a day for who has chosen that.
//! How it is asked, fetched and checked is in os/update.rs.
use crate::os;
use crate::os::update::{self, Release, Source};
use crate::setup;
use crate::shell::Shell;
use crate::sys::Msg;
use std::time::{Duration, Instant};

/// Not in the first moments, when the network may not be there yet and the start should be light.
const AFTER_START: Duration = Duration::from_secs(90);
/// How often to see whether the look of the day is due. It asks GitHub at most once in 24 hours.
const AGAIN: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Nothing has been asked.
    Rest,
    Looking,
    Newest,
    /// A newer one is out.
    Out(Release),
    /// Being fetched, with how many of 100 have come.
    Fetching(Release, u8),
    /// Checked and started; it ends this copy in a moment.
    Starting(Release),
    /// What did not work, and what was wanted, if something was.
    Failed(Option<Release>, &'static str),
}
impl Step {
    /// Something is under way, and another click would start it twice.
    pub fn busy(&self) -> bool {
        matches!(self, Step::Looking | Step::Fetching(..) | Step::Starting(_))
    }
    /// The newer version that is known of.
    pub fn release(&self) -> Option<&Release> {
        match self {
            Step::Out(r) | Step::Fetching(r, _) | Step::Starting(r) => Some(r),
            Step::Failed(r, _) => r.as_ref(),
            Step::Rest | Step::Looking | Step::Newest => None,
        }
    }
}

pub struct Newer {
    pub step: Step,
    /// Only the installed copy updates itself. One that is only looked at says where the new one is.
    pub installed: bool,
    next: Instant,
}
impl Default for Newer {
    fn default() -> Self {
        Self { step: Step::Rest, installed: setup::installed(), next: Instant::now() + AFTER_START }
    }
}

impl Shell {
    /// The button on the About page.
    pub fn newer_click(&mut self) {
        match self.newer.step.clone() {
            s if s.busy() => return,
            Step::Out(r) | Step::Failed(Some(r), _) => {
                if self.newer.installed {
                    self.newer.step = Step::Fetching(r.clone(), 0);
                    self.fetch_newer(r);
                } else {
                    // Installing is more than somebody asks for who only has a look.
                    self.page_of_releases();
                }
            }
            _ => {
                self.newer.step = Step::Looking;
                self.sys.update(|link| {
                    let step = match update::look(&Source::github(), update::own()) {
                        Ok(Some(r)) => Step::Out(r),
                        Ok(None) => Step::Newest,
                        Err(why) => Step::Failed(None, why),
                    };
                    link.tell(Msg::Update(step, false));
                });
            }
        }
        self.settle();
        self.touch();
    }
    fn fetch_newer(&mut self, release: Release) {
        self.sys.update(move |link| {
            let tell = |step| link.tell(Msg::Update(step, false));
            let mut last = 0;
            let fetched = update::fetch(&Source::github(), release.version, update::own(), &mut |p| {
                // Often enough to be seen to move, and no oftener.
                if p >= last + 4 || p == 100 && last != 100 {
                    last = p;
                    tell(Step::Fetching(release.clone(), p));
                }
            });
            let done = fetched.and_then(|checked| {
                tell(Step::Starting(release.clone()));
                // It ends us on the way, so whatever comes after this line is about something that did not work.
                setup::forget_why();
                update::ended(update::install(checked, false)?)
            });
            match done {
                Ok(code) if code.success() => {}
                // Said once for each time somebody tries, so what is kept of it is little.
                Ok(_) => tell(Step::Failed(Some(release.clone()), setup::why_not().map_or("It could not be installed. Nothing has changed.", |w| w.leak()))),
                Err(why) => tell(Step::Failed(Some(release.clone()), why)),
            }
        });
    }
    fn page_of_releases(&mut self) {
        if !self.discreet {
            self.show(None);
            crate::os::window::allow();
            os::open(crate::base::release::RELEASES);
        }
    }
    /// The toggle was turned. On: look soon.
    pub fn newer_daily(&mut self) {
        self.newer.next = Instant::now();
    }
    /// The look of the day, if it was chosen. The shell wakes every minute for its clock, which is often enough for this.
    pub fn newer_tick(&mut self, now: Instant) {
        if !self.leads() || !self.prefs.update_daily || now < self.newer.next || self.newer.step.busy() {
            return;
        }
        self.newer.next = now + AGAIN;
        let today = os::now();
        self.sys.update(move |link| {
            if let Some(r) = update::daily(&Source::github(), &os::home().join("looked"), today, update::own()) {
                link.tell(Msg::Update(Step::Out(r), true));
            }
        });
    }
    /// `quiet`: from the look of the day, which does not cut into what somebody is doing, and does not take away the notes of
    /// the same version, which it may not have.
    pub fn on_newer(&mut self, step: Step, quiet: bool) {
        let version = |s: &Step| s.release().map(|r| r.version);
        if quiet && (self.newer.step.busy() || version(&self.newer.step) == version(&step)) {
            return;
        }
        self.newer.step = step;
        self.settle();
        self.touch();
    }
}
