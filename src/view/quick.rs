//! Quick settings: one page with everything at a glance, and a page for each thing that has more to it.
use super::*;
use crate::prefs::{Clock, Dock, Material, Music, Pace, Size, MOST_FRAME};
use crate::shell::quick::*;
use crate::theme::oklch;

/// Where the pages lie beside each other; the way they slide follows from that.
fn rank(p: Page) -> i32 {
    [Page::Main, Page::Tray, Page::Net, Page::Blue, Page::Sound, Page::News, Page::Look, Page::About].iter().position(|q| *q == p).unwrap_or(0) as i32
}
const FROM: (f32, f32) = (0.0, -6.0);

impl Shell {
    pub(super) fn draw_quick(&mut self) {
        let p = self.quick_in.x;
        if p < 0.01 {
            return;
        }
        let right = self.g.w - self.side.x;
        let inside = rect(right - self.quick_w.x, BAR - 4.0, self.quick_w.x + 34.0, self.quick_d.x + 4.0);
        // A longer page is uncovered from the top; its end comes out of the dark instead of from behind a knife.
        let to_go = (self.quick_d.goal - self.quick_d.x).abs().max(self.page_h(self.page) - self.quick_h());
        self.g.clip_soft(inside, 34.0, (to_go * 1.5).clamp(0.0, 40.0));
        self.grown((right, BAR), self.quick_w.x, QUICK_W, p);
        let spots = self.spots.len();
        let (x, w) = (right - QUICK_W + 18.0, QUICK_W - 36.0);
        let y = BAR + TOP - self.page_up.x;
        let t = self.page_in.x;
        let way = (rank(self.page) - rank(self.page_was)).signum() as f32;
        if t < 1.0 {
            self.veil = (smooth(1.0 - t * 2.2), -34.0 * way * t);
            if self.veil.0 > 0.01 {
                self.leaf(self.page_was, p, x, y + self.page_up.x, w);
            }
            self.spots.truncate(spots);
            self.tracks.clear();
        }
        self.veil = (smooth(t * 1.5 - 0.5), 34.0 * way * (1.0 - t));
        self.leaf(self.page, p, x, y, w);
        self.veil = (1.0, 0.0);
        self.whole();
        self.g.unclip();
        if self.open != Some(Panel::Quick) {
            self.spots.truncate(spots);
        }
        // What has been scrolled out of sight takes no clicks.
        let seen = rect(inside.x, BAR, inside.w, inside.bottom() - BAR);
        for s in self.spots.iter_mut().skip(spots) {
            let (top, end) = (s.1.y.max(seen.y), s.1.bottom().min(seen.bottom()));
            (s.1.y, s.1.h) = (top, (end - top).max(0.0));
        }
    }
    fn leaf(&mut self, page: Page, p: f32, x: f32, y: f32, w: f32) {
        let end = match page {
            Page::Main => self.leaf_main(p, x, y, w),
            Page::Net => self.leaf_net(p, x, y, w),
            Page::Blue => self.leaf_blue(p, x, y, w),
            Page::Sound => self.leaf_sound(p, x, y, w),
            Page::Look => self.leaf_look(p, x, y, w),
            Page::Tray => self.leaf_tray(p, x, y, w),
            Page::News => self.leaf_news(p, x, y, w),
            Page::About => self.leaf_about(p, x, y, w),
        };
        debug_assert!((end - y + TOP + END - self.page_h(page)).abs() < 0.5, "{page:?} is {} deep, not {}", end - y + TOP + END, self.page_h(page));
        self.leaf_end = (page, end - y + TOP + END);
    }

    // ---------------------------------------------------------------- the pieces

    /// The name of a page and the way back. Says where the page goes on.
    pub(super) fn head(&mut self, p: f32, title: &str, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        self.part(p, 0, FROM);
        self.round_button(Id::Back, rect(x, y, 36.0, 36.0), i::LEFT, 12.0, false, true);
        self.g.text(title, rect(x + 48.0, y, w - 48.0, 36.0), 17.0, 700, t.text, Left);
        y + HEAD
    }
    fn group(&mut self, name: &str, note: &str, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let r = rect(x + 4.0, y + 12.0, w - 8.0, NAME - 16.0);
        self.g.text(name, r, 13.0, 600, t.dim, Left);
        self.g.text(note, Rect { x: r.x + 110.0, w: r.w - 110.0, ..r }, 13.0, 500, t.dim, Right);
        y + NAME
    }
    /// One thing of a list. `on`: the one that is in use.
    fn item(&mut self, id: Option<Id>, r: Rect, glyph: char, words: (&str, &str), on: bool) {
        let t = self.theme;
        let r = rect(r.x, r.y, r.w, LINE - 4.0);
        let (hot, down) = id.as_ref().map_or((0.0, 0.0), |i| self.feel(i));
        let o = match &id {
            Some(i) => self.anim(i, 2, on as u8 as f32, false),
            None => on as u8 as f32,
        };
        self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(24.0, 16.0, o.max(down)), t.raised.mix(t.higher, hot).mix(t.held, o));
        let ink = t.text.mix(t.on_held, o);
        self.g.icon(glyph, (r.x + 26.0, r.cy()), 18.0, ink);
        let w = r.w - 52.0 - 44.0;
        if words.1.is_empty() {
            self.g.text(words.0, rect(r.x + 50.0, r.y, w, r.h), 14.0, 600, ink, Left);
        } else {
            self.g.text(words.0, rect(r.x + 50.0, r.y + 7.0, w, 18.0), 14.0, 600, ink, Left);
            self.g.text(words.1, rect(r.x + 50.0, r.y + 25.0, w, 16.0), 12.0, 500, t.dim.mix(t.on_held, o), Left);
        }
        let a = self.g.alpha;
        self.g.alpha = a * o;
        self.g.icon(i::CHECK, (r.right() - 24.0, r.cy()), 14.0, ink);
        self.g.alpha = a;
        if let Some(id) = id {
            self.spot(&id, r);
        }
    }
    pub(super) fn foot(&mut self, p: f32, n: usize, words: &str, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        self.part(p, n, FROM);
        let r = rect(x, y + 12.0, w, FOOT - 12.0);
        let (hot, down) = self.feel(&Id::More);
        self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(22.0, 14.0, down), t.raised.mix(t.higher, hot));
        self.g.text(words, r, 13.5, 600, t.text, Centre);
        self.spot(&Id::More, r);
        y + FOOT
    }
    fn slider(&mut self, id: Id, r: Rect, v: f32, glyph: char) {
        let t = self.theme;
        let (_, down) = self.feel(&id);
        let (a, b) = (r.x + 24.0, r.right() - 24.0);
        let x = lerp(a, b, v.clamp(0.0, 1.0));
        let gap = lerp(6.0, 4.5, down);
        let slab = r.inset(0.0, 2.0);
        self.g.fill(rect(r.x, slab.y, x - gap - r.x, slab.h), 14.0, t.accent);
        self.g.fill(rect(x + gap, slab.y, r.right() - x - gap, slab.h), 14.0, t.raised);
        let bar = lerp(4.0, 2.5, down);
        self.g.fill(rect(x - bar / 2.0, r.y - 2.0, bar, r.h + 4.0), 2.0, t.accent);
        // The picture sits on whichever side has room for it.
        if v > 0.09 {
            self.g.icon(glyph, (r.x + 24.0, r.cy()), 18.0, t.on_accent);
        } else {
            self.g.icon(glyph, (x + gap + 24.0, r.cy()), 18.0, t.text);
        }
        if v < 0.8 {
            self.g.text(&format!("{}", (v * 100.0).round()), rect(r.right() - 64.0, r.y, 48.0, r.h), 13.5, 600, t.dim, Right);
        }
        self.spot(&id, r.inset(0.0, -4.0));
        self.tracks.push((id, a, b));
    }
    /// A small slider between `a` and `b`.
    fn thin(&mut self, id: Id, a: f32, b: f32, y: f32, v: f32) {
        let t = self.theme;
        let (hot, down) = self.feel(&id);
        let x = lerp(a + 2.0, b - 2.0, v.clamp(0.0, 1.0));
        self.g.fill(rect(a, y - 3.0, (x - 5.0 - a).max(0.0), 6.0), 3.0, t.accent);
        self.g.fill(rect(x + 5.0, y - 3.0, (b - x - 5.0).max(0.0), 6.0), 3.0, t.higher);
        let tall = 14.0 + hot * 2.0 + down * 2.0;
        self.g.fill(rect(x - 2.0, y - tall / 2.0, 4.0, tall), 2.0, t.accent);
        self.spot(&id, rect(a - 6.0, y - 12.0, b - a + 12.0, 24.0));
        self.tracks.push((id, a + 2.0, b - 2.0));
    }
    /// Some words of which one counts. The light glides to it.
    fn segment(&mut self, line: usize, right: f32, y: f32, words: &[&str], on: usize) {
        let t = self.theme;
        let wide: Vec<f32> = words.iter().map(|w| self.g.width(w, 13.0, 600).ceil() + 24.0).collect();
        let all: f32 = wide.iter().sum();
        let r = rect(right - all - 6.0, y + (SET - 34.0) / 2.0, all + 6.0, 34.0);
        self.g.fill(r, 17.0, t.raised);
        let start = |n: usize| r.x + 3.0 + wide[..n].iter().sum::<f32>();
        let id = Id::Set(line, usize::MAX);
        let key = |s: &mut Self, part: u8, goal: f32| s.anim(&id, part, goal / 400.0, false) * 400.0;
        let (off, w) = (key(self, 0, start(on) - r.x), key(self, 1, wide[on]));
        let lit = rect(r.x + off, r.y + 3.0, w, 28.0);
        self.g.fill(lit, 14.0, t.accent);
        for (n, word) in words.iter().enumerate() {
            let b = rect(start(n), r.y, wide[n], r.h);
            let id = Id::Set(line, n);
            let (hot, _) = self.feel(&id);
            let near = (1.0 - (b.cx() - lit.cx()).abs() / b.w).clamp(0.0, 1.0);
            self.g.text(word, b, 13.0, 600, t.dim.mix(t.text, hot).mix(t.on_accent, near), Centre);
            self.spot(&id, b.inset(0.0, -5.0));
        }
    }
    pub(super) fn toggle(&mut self, line: usize, right: f32, y: f32, on: bool) {
        let t = self.theme;
        let id = Id::Set(line, 0);
        let (hot, down) = self.feel(&id);
        let o = self.anim(&id, 2, on as u8 as f32, false);
        let r = rect(right - 50.0, y + (SET - 30.0) / 2.0, 50.0, 30.0);
        self.g.fill(r, 15.0, t.raised.mix(t.higher, hot).mix(t.accent, o));
        // The knob is a drop: it grows when it is on, and stretches while it is held.
        let s = lerp(14.0, 22.0, o);
        let wide = s + down * 5.0;
        let c = lerp(r.x + 15.0, r.right() - 15.0, o) + down * lerp(2.5, -2.5, o);
        self.g.fill(rect(c - wide / 2.0, r.cy() - s / 2.0, wide, s), s / 2.0, t.dim.mix(t.on_accent, o));
    }

    // ---------------------------------------------------------------- the pages

    /// A picture that switches, and words that lead to more.
    fn tile(&mut self, id: Id, more: Page, r: Rect, on: bool, glyph: char, words: (&str, &str)) {
        let t = self.theme;
        let (hot, down) = self.feel(&id);
        let (warm, held) = self.feel(&Id::Go(more));
        let o = self.anim(&id, 2, on as u8 as f32, false);
        let squeeze = down.max(held);
        self.g.fill(r.inset(squeeze * 1.5, squeeze * 1.5), lerp(lerp(r.h / 2.0, 20.0, o), 15.0, squeeze), t.raised.mix(t.higher, warm.max(hot) * 0.7).mix(t.accent, o));
        let ink = t.text.mix(t.on_accent, o);
        let c = (r.x + 30.0, r.cy());
        self.g.fill(rect(c.0 - 20.0, c.1 - 20.0, 40.0, 40.0), 20.0, ink.faint(0.12 * hot.max(0.0)));
        self.g.icon(glyph, c, 19.0, ink);
        let w = r.w - 58.0 - 30.0;
        self.g.text(words.0, rect(r.x + 56.0, r.y + 12.0, w, 18.0), 14.0, 600, ink, Left);
        self.g.text(words.1, rect(r.x + 56.0, r.y + 31.0, w, 16.0), 12.0, 500, t.dim.mix(t.on_accent, o), Left);
        self.g.icon(i::RIGHT, (r.right() - 18.0 + warm * 2.0, r.cy()), 11.0, t.dim.mix(t.on_accent, o));
        self.spot(&Id::Go(more), r);
        self.spot(&id, rect(r.x, r.y, 54.0, r.h));
    }
    fn small_tile(&mut self, id: Id, r: Rect, on: bool, glyph: char) {
        let t = self.theme;
        let (hot, down) = self.feel(&id);
        let o = self.anim(&id, 2, on as u8 as f32, false);
        self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(lerp(r.h / 2.0, 18.0, o), 13.0, down), t.raised.mix(t.higher, hot).mix(t.accent, o));
        self.g.icon(glyph, r.middle(), 19.0, t.text.mix(t.on_accent, o));
        self.spot(&id, r);
    }
    fn leaf_main(&mut self, p: f32, x: f32, mut y: f32, w: f32) -> f32 {
        let t = self.theme;
        self.part(p, 0, FROM);
        let c = rect(x, y, w, 60.0).split(2, 8.0);
        let n = self.net.clone();
        let (name, glyph) = if n.wifi.is_none() { ("Network", if n.online { i::CABLE } else { i::OFFLINE }) } else { ("Wi-Fi", i::WIFI[3]) };
        let sub = match () {
            _ if n.wifi == Some(false) => "Off",
            _ if !n.online => "Not connected",
            _ if self.discreet => "Connected",
            _ => n.name.as_str(),
        };
        self.tile(Id::Wifi, Page::Net, c[0], n.wifi == Some(true) || n.wifi.is_none() && n.online, glyph, (name, sub));
        let device = n.gadgets.iter().find(|d| d.connected).map(|d| d.name.as_str());
        let sub = match n.bluetooth {
            None => "Not available",
            Some(false) => "Off",
            Some(true) => device.filter(|_| !self.discreet).unwrap_or("On"),
        };
        self.tile(Id::Bluetooth, Page::Blue, c[1], n.bluetooth == Some(true), i::BLUETOOTH, ("Bluetooth", sub));
        y += 68.0;

        self.part(p, 1, FROM);
        let c = rect(x, y, w, 52.0).split(6, 8.0);
        self.small_tile(Id::Dark, c[0], self.dark, i::MOON);
        self.small_tile(Id::Glass, c[1], self.prefs.material == Material::Glass, i::GLASS);
        self.small_tile(Id::Awake, c[2], self.awake, i::AWAKE);
        self.small_tile(Id::Pick, c[3], false, i::PICKER);
        self.small_tile(Id::Sheet, c[4], false, i::KEYBOARD);
        self.small_tile(Id::Go(Page::Look), c[5], false, i::GEAR);
        self.news_dot((c[5].cx() + 12.0, c[5].cy() - 10.0));
        y += 64.0;

        self.part(p, 2, FROM);
        self.slider(Id::Volume, rect(x, y, w - 54.0, SLIDE), self.shown_volume.x, self.speaker());
        self.round_button(Id::Go(Page::Sound), rect(x + w - 46.0, y + 2.0, 46.0, SLIDE - 4.0), i::RIGHT, 12.0, false, true);
        y += SLIDE;
        if self.light.is_some() {
            y += 8.0;
            self.part(p, 3, FROM);
            self.slider(Id::Light, rect(x, y, w, SLIDE), self.shown_light.x, i::SUN);
            y += SLIDE;
        }
        if !self.papers.is_empty() {
            y += 12.0;
            self.part(p, 4, FROM);
            let n = self.papers.len();
            let grow: Vec<f32> = (0..n).map(|k| 1.0 + self.paper_on(k) * 0.45 + self.feel(&Id::Paper(k)).0 * 0.18).collect();
            let unit = (w - 8.0 * (n - 1) as f32) / grow.iter().sum::<f32>();
            let mut at = x;
            for (k, g) in grow.iter().enumerate() {
                let r = rect(at, y, unit * g, 68.0);
                let on = self.paper_on(k);
                self.g.cover(&self.papers[k].1, r.inset(on * 5.0, on * 5.0), lerp(24.0, 13.0, on));
                if on > 0.01 {
                    self.g.ring(r.inset(1.25, 1.25), 17.0, 2.5, t.accent.faint(on));
                }
                self.spot(&Id::Paper(k), r);
                at += r.w + 8.0;
            }
            y += 68.0;
        }
        y += 12.0;

        self.part(p, 5, FROM);
        // The last one opens the session screen, where the rest of the ways to stop are.
        let all = [(Id::Lock, i::LOCK, "Lock"), (Id::Sleep, i::SLEEP, "Sleep?"), (Id::Restart, i::RESTART, "Restart?"), (Id::Power, i::POWER, "")];
        let sure: Vec<f32> = all.iter().map(|a| self.armed.as_ref().is_some_and(|b| b.0 == a.0) as u8 as f32).collect();
        let grow: Vec<f32> = all.iter().zip(&sure).map(|(a, s)| self.anim(&a.0, 3, *s, false)).collect();
        let unit = (w - 8.0 * 3.0) / grow.iter().map(|g| 1.0 + g * 1.4).sum::<f32>();
        let mut at = x;
        for ((id, glyph, word), g) in all.into_iter().zip(grow) {
            let r = rect(at, y, unit * (1.0 + g * 1.4), 46.0);
            let (hot, down) = self.feel(&id);
            self.g.fill(r.inset(down * 1.5, down * 1.5), lerp(23.0, 14.0, g.max(down)), t.raised.mix(t.higher, hot).mix(t.accent, g));
            let ink = t.text.mix(t.on_accent, g);
            let was = self.g.alpha;
            self.g.icon(glyph, (lerp(r.cx(), r.x + 24.0, g), r.cy()), 16.0, ink);
            self.g.alpha = was * smooth(g * 1.6 - 0.6);
            self.g.text(word, rect(r.x + 42.0, r.y, (r.w - 50.0).max(1.0), r.h), 13.5, 600, ink, Left);
            self.g.alpha = was;
            self.spot(&id, r);
            at += r.w + 8.0;
        }
        y + 46.0
    }
    fn paper_on(&mut self, k: usize) -> f32 {
        let on = self.papers[k].0.eq_ignore_ascii_case(&self.paper);
        self.anim(&Id::Paper(k), 2, on as u8 as f32, false)
    }

    fn leaf_net(&mut self, p: f32, x: f32, y: f32, w: f32) -> f32 {
        let n = self.net.clone();
        let mut y = self.head(p, if n.wifi.is_none() { "Network" } else { "Wi-Fi" }, x, y, w);
        self.part(p, 1, FROM);
        if n.networks.is_empty() {
            let words = match () {
                _ if n.wifi == Some(false) => ("Wi-Fi is off", ""),
                _ if n.blocked => ("Windows hides the networks", "It wants the location permission first"),
                _ if n.online => (if self.discreet { "Connected" } else { n.name.as_str() }, if n.wireless { "Wireless" } else { "By cable" }),
                _ => ("Not connected", ""),
            };
            self.item(None, rect(x, y, w, LINE), if n.wifi.is_none() { i::CABLE } else { i::WIFI[3] }, words, n.online);
            y += LINE;
        }
        for (k, net) in n.networks.iter().take(MOST_NETS).enumerate() {
            self.part(p, 1 + k, FROM);
            let bars = i::WIFI[((net.signal * 4.0) as usize).min(3)];
            let sub = match () {
                _ if net.connected => "Connected",
                _ if n.failed.as_ref() == Some(&net.name) => "That did not work",
                _ if net.known => "Known",
                _ if net.secure => "Needs a password",
                _ => "Open to everybody",
            };
            self.item(Some(Id::Join(k)), rect(x, y, w, LINE), bars, (if self.discreet { "A network" } else { &net.name }, sub), net.connected);
            y += LINE;
        }
        self.foot(p, 4, "Network settings", x, y, w)
    }
    fn leaf_blue(&mut self, p: f32, x: f32, y: f32, w: f32) -> f32 {
        let n = self.net.clone();
        let mut y = self.head(p, "Bluetooth", x, y, w);
        self.part(p, 1, FROM);
        if n.gadgets.is_empty() {
            let words = match n.bluetooth {
                None => ("This computer has no Bluetooth", ""),
                Some(false) => ("Bluetooth is off", ""),
                Some(true) => ("No devices yet", "Pair one in the Windows settings"),
            };
            self.item(None, rect(x, y, w, LINE), i::BLUETOOTH, words, false);
            y += LINE;
        }
        for (k, d) in n.gadgets.iter().take(MOST_NETS).enumerate() {
            self.part(p, 1 + k, FROM);
            let sub = match (d.connected, d.battery) {
                (true, Some(b)) => format!("Connected, {b} % left"),
                (true, None) => "Connected".into(),
                _ => "Not connected".into(),
            };
            self.item(None, rect(x, y, w, LINE), i::BLUETOOTH, (if self.discreet { "A device" } else { &d.name }, &sub), d.connected);
            y += LINE;
        }
        self.foot(p, 4, "Bluetooth settings", x, y, w)
    }
    fn leaf_sound(&mut self, p: f32, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let mut y = self.head(p, "Sound", x, y, w);
        let s = self.sound.out.clone();
        self.part(p, 1, FROM);
        if s.devices.is_empty() {
            self.item(None, rect(x, y, w, LINE), i::MUTE, ("Nothing to play sound on", ""), false);
            y += LINE;
        }
        for (k, d) in s.devices.iter().enumerate() {
            self.part(p, 1 + k, FROM);
            // "Speakers (Realtek Audio)": what it is, and what it belongs to.
            self.item(Some(Id::Output(k)), rect(x, y, w, LINE), if d.headphones { i::HEADPHONES } else { i::SPEAKERS }, (&d.name, &d.of), d.id == s.device);
            y += LINE;
        }
        y += 6.0;
        self.part(p, 2, FROM);
        self.slider(Id::Volume, rect(x, y, w - 54.0, SLIDE), self.shown_volume.x, self.speaker());
        self.small_tile(Id::Mute, rect(x + w - 46.0, y + 2.0, 46.0, SLIDE - 4.0), s.muted, i::MUTE);
        y += SLIDE;
        if !self.sound.mic.device.is_empty() {
            self.part(p, 3, FROM);
            let name = self.sound.mic.devices.iter().find(|d| d.id == self.sound.mic.device).map(|d| d.of.clone()).unwrap_or_default();
            y = self.group("Microphone", &name, x, y, w);
            let v = self.anim(&Id::Mic, 3, if self.sound.mic.muted { 0.0 } else { self.sound.mic.volume }, false);
            self.slider(Id::Mic, rect(x, y, w - 54.0, SLIDE), v, if self.sound.mic.muted { i::NO_MIC } else { i::MIC });
            self.small_tile(Id::MicMute, rect(x + w - 46.0, y + 2.0, 46.0, SLIDE - 4.0), self.sound.mic.muted, i::NO_MIC);
            y += SLIDE;
        }
        self.part(p, 4, FROM);
        y = self.group("Apps", "", x, y, w);
        let apps = self.heard().to_vec();
        if apps.is_empty() {
            self.item(None, rect(x, y, w, LINE), i::APP, ("No app is making a sound", ""), false);
            y += LINE;
        }
        for (k, a) in apps.iter().enumerate() {
            self.part(p, 4 + k, FROM);
            let was = self.g.alpha;
            self.g.alpha = was * lerp(1.0, 0.45, self.anim(&Id::AppMute(k), 2, a.muted as u8 as f32, false));
            self.picture(&a.exe, rect(x + 6.0, y + 7.0, 34.0, 34.0));
            let name = if a.exe.is_empty() { "Another program".into() } else { self.name(&a.exe) };
            self.g.text(&name, rect(x + 52.0, y + 5.0, w - 160.0, 18.0), 13.5, 600, t.text, Left);
            self.g.text(&format!("{}", (a.volume * 100.0).round()), rect(x + w - 106.0, y + 5.0, 54.0, 18.0), 12.5, 500, t.dim, Right);
            let v = self.anim(&Id::App(k), 3, a.volume, true);
            self.thin(Id::App(k), x + 52.0, x + w - 52.0, y + 33.0, v);
            self.g.alpha = was;
            self.small_tile(Id::AppMute(k), rect(x + w - 40.0, y + 4.0, 40.0, 40.0), a.muted, i::MUTE);
            y += LINE;
        }
        self.foot(p, 5, "Sound settings", x, y, w)
    }
    fn leaf_look(&mut self, p: f32, x: f32, y: f32, w: f32) -> f32 {
        let t = self.theme;
        let mut y = self.head(p, "Suave", x, y, w);
        let right = x + w;
        self.about_pill(right, y - HEAD + 2.0);
        let words = ["Material", "Colour", "Music", "Movement", "Frame", "Dock", "Dock icons", "Clock", "Processor and memory", "Suave moves the desktops"];
        for (n, word) in words.into_iter().enumerate() {
            self.part(p, 1 + n / 2, FROM);
            self.g.text(word, rect(x + 4.0, y, w - 60.0, SET), 14.0, 500, t.text, Left);
            let q = self.prefs.clone();
            match n {
                0 => self.segment(n, right, y, Material::WORDS, q.material.at()),
                1 => self.hues(n, right, y),
                2 => self.segment(n, right, y, Music::WORDS, q.music.at()),
                3 => self.segment(n, right, y, Pace::WORDS, q.pace.at()),
                4 => {
                    let v = self.anim(&Id::Frame, 3, q.frame / MOST_FRAME, true);
                    self.g.text(&format!("{}", q.frame), rect(right - 226.0, y, 30.0, SET), 13.0, 600, t.dim, Right);
                    self.thin(Id::Frame, right - 182.0, right - 4.0, y + SET / 2.0, v);
                }
                5 => self.segment(n, right, y, Dock::WORDS, q.dock.at()),
                6 => self.segment(n, right, y, Size::WORDS, q.icons.at()),
                7 => self.segment(n, right, y, Clock::WORDS, q.clock.at()),
                _ => {
                    self.toggle(n, right, y, [q.meters, q.glide][n - 8]);
                    self.spot(&Id::Set(n, 0), rect(x, y, w, SET));
                }
            }
            y += SET;
        }
        self.foot(p, 6, "All Windows settings", x, y, w)
    }
    /// Beside the name of the settings: what version this is, and whether there is a newer one.
    fn about_pill(&mut self, right: f32, y: f32) {
        let t = self.theme;
        let id = Id::Go(Page::About);
        let (hot, down) = self.feel(&id);
        let wide = self.g.width("About", 13.0, 600).ceil() + 28.0;
        let r = rect(right - wide, y, wide, 32.0);
        self.g.fill(r.inset(down, down), 16.0, t.raised.mix(t.higher, hot));
        self.g.text("About", r, 13.0, 600, t.text, Centre);
        self.news_dot((r.right() - 5.0, r.y + 5.0));
        self.spot(&id, r);
    }
    /// A small mark on the way to the About page while a newer version is known.
    fn news_dot(&mut self, at: (f32, f32)) {
        if self.newer.step.release().is_some() {
            self.g.fill(rect(at.0 - 4.0, at.1 - 4.0, 8.0, 8.0), 4.0, self.theme.accent);
        }
    }
    /// The wallpaper's own colour first, then some to choose from.
    fn hues(&mut self, line: usize, right: f32, y: f32) {
        const STEP: f32 = 30.0;
        let t = self.theme;
        let on = self.prefs.hue.and_then(|h| HUES.iter().position(|q| *q == h)).map_or(0, |k| k + 1);
        let left = right - STEP * (HUES.len() + 1) as f32;
        let at = self.anim(&Id::Set(line, usize::MAX), 0, on as f32, false);
        let c = |k: f32| (left + (k + 0.5) * STEP, y + SET / 2.0);
        let ring = c(at);
        self.g.ring(rect(ring.0 - 13.0, ring.1 - 13.0, 26.0, 26.0), 13.0, 2.0, t.accent);
        for k in 0..=HUES.len() {
            let id = Id::Set(line, k);
            let (hot, down) = self.feel(&id);
            let (cx, cy) = c(k as f32);
            let s = 18.0 + hot * 2.0 - down * 2.0;
            let r = rect(cx - s / 2.0, cy - s / 2.0, s, s);
            if k == 0 {
                match self.papers.iter().find(|q| q.0.eq_ignore_ascii_case(&self.paper)) {
                    Some(b) => self.g.cover(&b.1, r, s / 2.0),
                    None => self.g.fill(r, s / 2.0, t.higher),
                }
            } else {
                self.g.fill(r, s / 2.0, if self.dark { oklch(0.80, 0.115, HUES[k - 1] as f32) } else { oklch(0.60, 0.13, HUES[k - 1] as f32) });
            }
            self.spot(&id, rect(cx - STEP / 2.0, y, STEP, SET));
        }
    }
}
