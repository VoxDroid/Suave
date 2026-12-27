//! The menu of the bar itself: behind a right click on the mark or on an empty place, and behind Win+X. The list of keyboard
//! layouts is the same kind of thing. It swells out of the bar where it was asked for, and its lines are those of the dock's menu.
use super::dock::layout::{self, Row};
use super::*;
use crate::os::keys;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// What Windows has behind Win+X.
    #[default]
    Mark,
    /// What the taskbar has on an empty place.
    Empty,
    Tongues,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deed {
    TaskManager,
    Settings,
    Terminal,
    Explorer,
    Run,
    Devices,
    Disks,
    Apps,
    /// The session screen.
    Power,
    BarSettings,
    ShowDesktop,
    Quiet,
}

pub const WIDE: f32 = 244.0;
const WIDE_TONGUES: f32 = 304.0;
/// From the ends of the bar, clear of the corners of the frame.
const CLEAR: f32 = 30.0;
/// It begins about as narrow as what is clicked.
const SLIM: f32 = 46.0;
const SPEED: f32 = 23.0;
/// Where the mark is along the bar: its menu comes out there, also for the keys.
pub const AT_MARK: f32 = 28.0;

pub struct BarMenu {
    /// Is it meant to be out?
    pub up: bool,
    pub kind: Kind,
    /// Where along the bar it was asked for.
    at: f32,
    /// Its middle along the bar, how long it is there and how far it stands out, and how far its lines have come.
    pub x: Spring,
    pub w: Spring,
    pub h: Spring,
    pub come: Spring,
    pub sel: Option<Row>,
    /// The line chosen last. A tour looks at it instead of having it done.
    pub done: Option<Deed>,
}
impl Default for BarMenu {
    fn default() -> Self {
        let px = || Spring::px(0.0, SPEED);
        BarMenu { up: false, kind: Kind::Mark, at: 0.0, x: px(), w: px(), h: px(), come: Spring::unit(0.0, SPEED), sel: None, done: None }
    }
}
impl BarMenu {
    pub fn springs(&self) -> [&Spring; 4] {
        [&self.x, &self.w, &self.h, &self.come]
    }
    pub fn springs_mut(&mut self) -> [&mut Spring; 4] {
        [&mut self.x, &mut self.w, &mut self.h, &mut self.come]
    }
}

impl Shell {
    pub fn barmenu_rows(&self) -> Vec<Row> {
        use Deed::*;
        let of = |deeds: &[Deed]| deeds.iter().map(|d| Row::Bar(*d)).collect::<Vec<_>>();
        match self.menu.kind {
            Kind::Mark => [of(&[TaskManager, Settings, Terminal, Explorer, Run]), vec![Row::Gap], of(&[Devices, Disks, Apps]), vec![Row::Gap], of(&[Power])].concat(),
            Kind::Empty => of(&[BarSettings, TaskManager, ShowDesktop, Quiet]),
            Kind::Tongues => (0..self.items.tongues.len()).map(Row::Tongue).collect(),
        }
    }
    /// How wide and high it is when it is out.
    pub fn barmenu_size(&self) -> (f32, f32) {
        let wide = if self.menu.kind == Kind::Tongues { WIDE_TONGUES } else { WIDE };
        (wide, layout::tall(&self.barmenu_rows()))
    }
    /// The box as it is.
    pub fn barmenu_box(&self) -> Rect {
        let m = &self.menu;
        self.bar_at.rect(self.screen(), m.x.x - m.w.x / 2.0, m.w.x, self.bar(), m.h.x)
    }
    /// The box as it is going to be.
    pub fn barmenu_goal(&self) -> Rect {
        let m = &self.menu;
        self.bar_at.rect(self.screen(), m.x.goal - m.w.goal / 2.0, m.w.goal, self.bar(), m.h.goal)
    }
    /// Where the middle of a box this long comes to stand: as near to where it was asked for as the bar allows.
    fn barmenu_middle(&self, long: f32) -> f32 {
        let bar = self.bar_at;
        let (first, last) = bar.ends();
        let low = self.thick(first) + CLEAR + long / 2.0;
        let high = bar.length(self.screen()) - self.thick(last) - CLEAR - long / 2.0;
        self.menu.at.clamp(low, high.max(low)).round()
    }
    pub fn barmenu_aim(&mut self) {
        if self.menu.up {
            let (w, h) = self.barmenu_size();
            let (long, deep) = self.bar_at.turn(w, h);
            let x = self.barmenu_middle(long);
            self.menu.x.go(x);
            self.menu.w.go(long);
            self.menu.h.go(deep);
            self.menu.come.go(1.0);
        } else {
            self.menu.come.go(0.0);
            self.menu.h.go(0.0);
            self.menu.w.go(SLIM);
        }
    }
    /// Let it swell out of the bar at this place along it. Asked for again where it is, it goes.
    pub fn bar_menu(&mut self, kind: Kind, at: f32) {
        if self.hidden || self.leaving.is_some() {
            return;
        }
        let out = self.menu.h.x > 1.0;
        self.turn(Some(Panel::Bar), true);
        self.level_until = None;
        self.level_d.go(0.0);
        (self.menu.kind, self.menu.at, self.menu.up, self.menu.sel) = (kind, at, true, None);
        // The light under the chosen line is the search's, and starts anew.
        self.mark = None;
        if !out {
            let (w, h) = self.barmenu_size();
            let long = self.bar_at.turn(w, h).0;
            let x = self.barmenu_middle(long);
            // It begins where it was asked for, as far as it will reach there.
            let reach = (long - SLIM).max(0.0) / 2.0;
            self.menu.x.set(at.clamp(x - reach, x + reach));
            self.menu.w.set(SLIM);
            self.menu.h.set(0.0);
        }
        self.menu.come.set(0.0);
        self.barmenu_aim();
        self.touch();
        self.settle();
    }
    /// Back into the bar. It is `turn` that sees to this, whatever takes the menu's place.
    pub(super) fn barmenu_close(&mut self) {
        if !self.menu.up {
            return;
        }
        (self.menu.up, self.menu.sel) = (false, None);
        self.barmenu_aim();
        self.touch();
    }
    /// Is the pointer on what has come out? Not counting the bar it hangs on.
    pub fn on_barmenu(&self) -> bool {
        self.mouse.is_some_and(|m| self.barmenu_goal().has(m.0, m.1))
    }
    /// Gone at once.
    pub fn barmenu_drop(&mut self) {
        if self.open == Some(Panel::Bar) {
            self.open = None;
        }
        (self.menu.up, self.menu.sel) = (false, None);
        self.menu.h.set(0.0);
        self.menu.come.set(0.0);
    }
    pub fn barmenu_key(&mut self, k: VIRTUAL_KEY) {
        let by = match k {
            VK_UP => -1,
            VK_TAB if win::held(VK_SHIFT) => -1,
            VK_DOWN | VK_TAB => 1,
            VK_RETURN => return self.menu.sel.into_iter().for_each(|row| self.barmenu_row(row)),
            _ => return,
        };
        self.menu.sel = layout::step(&self.barmenu_rows(), self.menu.sel, by);
        self.touch();
    }
    /// A line was chosen.
    pub fn barmenu_row(&mut self, row: Row) {
        match row {
            Row::Tongue(n) => {
                let id = self.items.tongues.get(n).map(|t| t.id);
                self.turn(None, true);
                id.into_iter().for_each(|id| self.choose_tongue(id));
            }
            Row::Bar(deed) => self.bar_deed(deed),
            _ => {}
        }
    }
    fn bar_deed(&mut self, deed: Deed) {
        self.menu.done = Some(deed);
        match deed {
            Deed::BarSettings => self.quick(Page::Bar),
            Deed::Power => self.show(Some(Panel::Session)),
            Deed::Quiet => {
                self.turn(None, true);
                self.set(Opt::Quiet, 0);
            }
            Deed::ShowDesktop => {
                self.turn(None, true);
                // Windows does it best itself.
                if !self.discreet {
                    keys::press(&[VK_LWIN, VK_D]);
                }
            }
            _ => {
                // Whatever is started may only come to the front while the keyboard is still ours to give.
                self.turn(None, false);
                if self.discreet {
                    return;
                }
                window::allow();
                let what = match deed {
                    // The dialog is Explorer's, which answers its key also with the taskbar away.
                    Deed::Run => return keys::press(&[VK_LWIN, VK_R]),
                    Deed::TaskManager => os::tool("taskmgr.exe"),
                    Deed::Settings => "ms-settings:".into(),
                    Deed::Explorer => os::tool("explorer.exe"),
                    Deed::Devices => os::tool("devmgmt.msc"),
                    Deed::Disks => os::tool("diskmgmt.msc"),
                    Deed::Apps => "ms-settings:appsfeatures".into(),
                    _ => os::tool("wt.exe"),
                };
                os::spawn("open", move || {
                    // Where there is no Terminal there is still PowerShell.
                    if !os::open(&what) && deed == Deed::Terminal {
                        os::open(&os::tool("powershell.exe"));
                    }
                });
            }
        }
    }
}
