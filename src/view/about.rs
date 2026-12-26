//! The page about Suave: which version this is, whether there is a newer one, and the way to it.
use super::*;
use crate::newer::Step;
use crate::settings::Opt;
use crate::shell::quick::*;

const CARD: f32 = 72.0;
/// The words about how things stand, without what has changed.
const STATE: f32 = 52.0;
const NOTE_LINE: f32 = 22.0;
const MOST_LINES: usize = 4;
const BUTTON: f32 = 46.0;
/// The way back to how it was made, and the air above it.
const RESET: f32 = 52.0;

impl Shell {
    /// What has changed: the lines that are shown, and how many are not.
    fn whats_new(&self) -> (&[String], usize) {
        let all: &[String] = match &self.newer.step {
            Step::Out(r) => &r.notes,
            _ => &[],
        };
        // The last line says how many more there are.
        let shown = if all.len() > MOST_LINES { MOST_LINES - 1 } else { all.len() };
        (&all[..shown], all.len() - shown)
    }
    fn state_h(&self) -> f32 {
        let (lines, more) = self.whats_new();
        match lines.len() + (more > 0) as usize {
            0 => STATE,
            n => STATE + n as f32 * NOTE_LINE + 8.0,
        }
    }
    /// How long the page is, below its name.
    pub fn about_h(&self) -> f32 {
        CARD + 8.0 + self.state_h() + 12.0 + BUTTON + 8.0 + SET + TIP + FOOT + RESET
    }
    pub(super) fn leaf_about(&mut self, p: f32, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let from = (0.0, -6.0);
        let mut y = y;

        self.part(p, 1, from);
        self.g.fill(rect(x, y, w, CARD), 24.0, t.raised);
        let badge = rect(x + 14.0, y + 14.0, 44.0, 44.0);
        self.g.fill(badge, 15.0, t.accent);
        self.g.mark(badge.inset(12.0, 12.0), t.on_accent);
        self.g.text("Suave", rect(x + 72.0, y + 17.0, w - 90.0, 20.0), 17.0, 700, t.text, Left);
        self.g.text(&format!("Version {}", env!("CARGO_PKG_VERSION")), rect(x + 72.0, y + 39.0, w - 90.0, 16.0), 12.5, 500, t.dim, Left);
        y += CARD + 8.0;

        self.part(p, 2, from);
        y = self.about_state(x, y, w);
        y += 12.0;

        self.part(p, 3, from);
        self.about_button(rect(x, y, w, BUTTON));
        y += BUTTON + 8.0;

        self.part(p, 4, from);
        self.g.text("Look by itself once a day", rect(x + 4.0, y, w - 60.0, SET), 14.0, 500, t.text, Left);
        self.toggle(Opt::Daily, x + w, y, self.prefs.update_daily);
        self.spot(&Id::Set(Opt::Daily, 0), rect(x, y, w, SET));
        y += SET;
        self.g.text("It asks github.com which version is the newest", rect(x + 4.0, y, w - 8.0, TIP), 12.0, 500, t.dim, Left);
        y += TIP;
        y = self.foot(p, 5, "Project page", x, y, w);
        self.part(p, 6, from);
        self.reset_button(rect(x, y + 8.0, w, RESET - 8.0));
        y + RESET
    }
    /// It asks first, as what ends the session does.
    fn reset_button(&mut self, r: Rect) {
        let t = self.theme;
        let id = Id::Reset;
        let (hot, down) = self.feel(&id);
        let sure = self.armed.as_ref().is_some_and(|a| a.0 == id);
        let g = self.anim(&id, 3, sure as u8 as f32, false);
        self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(r.h / 2.0, 14.0, g.max(down)), t.raised.mix(t.higher, hot).mix(t.accent, g));
        let words = if sure { "Click again: everything as it was made" } else { "Back to how it was made" };
        self.turning("reset", words, true, r, 13.5, 600, t.text.mix(t.on_accent, g), Centre);
        self.spot(&id, r);
    }
    /// How things stand, and what a newer version brings.
    fn about_state(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let h = self.state_h();
        let step = self.newer.step.clone();
        let new = step.release().is_some() && !matches!(step, Step::Failed(..));
        let daily = self.prefs.update_daily;
        let (glyph, title, sub) = match &step {
            Step::Rest if daily => (i::SYNC, "It looks once a day".into(), "Nothing newer is known".into()),
            Step::Rest => (i::SYNC, "Not looked yet".into(), "Suave asks only when you want it to".into()),
            Step::Looking => (i::SYNC, "Looking for a new version".into(), "Asking github.com".into()),
            Step::Newest => (i::CHECK, "You have the newest".into(), "There is nothing newer on GitHub".into()),
            Step::Out(r) if r.notes.is_empty() => (i::DOWNLOAD, format!("Suave {} is out", r.version), "Your settings stay as they are".into()),
            Step::Out(r) => (i::DOWNLOAD, format!("Suave {} is out", r.version), "What is new in it".into()),
            Step::Fetching(r, n) => (i::DOWNLOAD, format!("Fetching Suave {}", r.version), format!("{n} %")),
            Step::Starting(r) => (i::DOWNLOAD, format!("Installing Suave {}", r.version), "It starts again by itself".into()),
            Step::Failed(_, why) => (i::WARNING, "That did not work".into(), why.to_string()),
        };
        let shade = self.anim(&Id::Update, 2, new as u8 as f32, false);
        let ink = t.text.mix(t.on_held, shade);
        let faint = t.dim.mix(t.on_held, shade);
        self.g.fill(rect(x, y, w, h), 24.0, t.raised.mix(t.held, shade));
        self.g.icon(glyph, (x + 27.0, y + STATE / 2.0), 17.0, ink);
        self.turning("newer", &title, true, rect(x + 52.0, y + 8.0, w - 68.0, 18.0), 14.0, 600, ink, Left);
        // Numbers that count up do not turn over each time.
        let count = matches!(step, Step::Fetching(..));
        self.turning("newer-more", &sub, !count, rect(x + 52.0, y + 28.0, w - 68.0, 16.0), 12.0, 500, faint, Left);
        let (lines, more) = self.whats_new();
        let mut lines: Vec<(bool, String)> = lines.iter().map(|l| (true, l.clone())).collect();
        if more > 0 {
            lines.push((false, format!("and {more} more")));
        }
        // They come in after the words above them, not before.
        let seen = self.anim(&Id::Update, 5, !lines.is_empty() as u8 as f32, false);
        let alpha = self.g.alpha;
        self.g.alpha = alpha * smooth(seen * 1.6 - 0.6);
        for (k, (dot, line)) in lines.iter().enumerate() {
            let r = rect(x + 52.0, y + STATE + k as f32 * NOTE_LINE, w - 68.0, NOTE_LINE);
            if *dot {
                self.g.fill(rect(x + 25.0, r.cy() - 2.0, 4.0, 4.0), 2.0, faint);
            }
            self.g.text(line, r, 13.0, 500, if *dot { ink } else { faint }, Left);
        }
        self.g.alpha = alpha;
        y + h
    }
    /// The one thing there is to do here. While the program comes, it fills up.
    fn about_button(&mut self, r: Rect) {
        let t = self.theme;
        let id = Id::Update;
        let (hot, down) = self.feel(&id);
        let busy = self.newer.step.busy();
        let (words, strong) = match &self.newer.step {
            Step::Rest | Step::Newest => ("Look for a new version".to_string(), false),
            Step::Failed(None, _) => ("Try again".to_string(), false),
            Step::Failed(Some(_), _) => ("Try again".to_string(), true),
            Step::Out(x) if self.newer.installed => (format!("Update to {}", x.version), true),
            Step::Out(x) => (format!("Get {} from GitHub", x.version), true),
            Step::Looking => ("Looking".to_string(), false),
            Step::Fetching(..) => ("Fetching".to_string(), false),
            Step::Starting(_) => ("Installing".to_string(), false),
        };
        let come = match self.newer.step {
            Step::Fetching(_, n) => n as f32 / 100.0,
            Step::Starting(_) => 1.0,
            _ => 0.0,
        };
        let come = self.anim(&id, 3, come, false);
        let lit = self.anim(&id, 4, strong as u8 as f32, false);
        let round = lerp(BUTTON / 2.0, 14.0, down);
        let slab = r.inset(down * 1.5, down * 1.5);
        self.g.fill(slab, round, t.raised.mix(t.higher, if busy { 0.0 } else { hot }).mix(t.accent, lit));
        let ink = if busy { t.dim } else { t.text.mix(t.on_accent, lit) };
        self.g.text(&words, r, 13.5, 600, ink, Centre);
        if come > 0.005 {
            // The part that has come is drawn once more, in the colours of what is done.
            let done = rect(slab.x, slab.y, slab.w * come, slab.h);
            self.g.clip(done, 0.0);
            self.g.fill(slab, round, t.accent);
            self.g.text(&words, r, 13.5, 600, t.on_accent, Centre);
            self.g.unclip();
        }
        if !busy {
            self.spot(&id, r);
        }
    }
}
