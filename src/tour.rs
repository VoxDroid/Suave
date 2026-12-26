//! The shell shows itself: every panel once, with pictures of what it drew and the time of every frame.
use crate::base::colour::dominant;
use crate::base::field::Field;
use crate::base::rect::{rect, Rect};
use crate::base::release::Version;
use crate::base::todo::List;
use crate::newer::{Step, DAILY};
use crate::os::keys::Key;
use crate::os::media::Track;
use crate::os::paper;
use crate::os::pick;
use crate::os::picture::{load, save, Picture};
use crate::os::toast::{Event, Toast};
use crate::os::tray::{Icon, Which};
use crate::os::update::Release;
use crate::os::window::Window;
use crate::shell::overview::layout::{Win, Zone};
use crate::shell::{Id, Page, Panel, Shell, What, BAR};
use crate::sys::Msg;
use crate::win::{Button, Ev};
use std::path::PathBuf;
use std::time::{Duration, Instant};

enum Do {
    Wait(u64),
    /// However long it takes on a busy computer, but not for ever.
    Until(fn(&Shell) -> bool),
    Now(fn(&mut Shell)),
    Shot(&'static str),
    /// Something that must be true now.
    Check(&'static str, fn(&mut Shell) -> bool),
    /// The frames from here on belong to this.
    Part(&'static str),
    /// Something, and the pictures of what it does, a sixtieth of a second apart, cut to a part of the screen.
    Film(&'static str, fn(&mut Shell), (u32, u32, u32, u32)),
    /// Pretend that a song plays, or that it has stopped.
    Music(bool),
    /// Put this wallpaper behind everything, and have its colour. In the round "show" only.
    Dress(&'static str),
    /// A picture with the loupe over this point, in parts of the screen: what it shows is what is there.
    Loupe(&'static str, (f32, f32)),
    /// From here on it is another round, for those who want only one of them.
    Round(&'static str),
}
use Do::*;

pub struct Tour {
    dir: PathBuf,
    /// Where the wallpapers of the round "show" are.
    papers: PathBuf,
    steps: std::vec::IntoIter<Do>,
    until: Instant,
    due: Option<(fn(&Shell) -> bool, Instant)>,
    back: Option<Picture>,
    part: &'static str,
    music: Option<Instant>,
    /// Since the one before; then hearing, painting, sending and showing, in milliseconds.
    checks: Vec<(&'static str, bool)>,
    frames: Vec<(&'static str, Option<Duration>, [f32; 4])>,
}

fn ask(s: &mut Shell, q: &str) {
    s.query = Field::new(q);
    s.find();
}

fn note(id: u32, title: &str, body: &str) -> Toast {
    Toast { id, app: "Messages".into(), source: String::new(), title: title.into(), body: body.into(), icon: None, at: crate::os::now() - id as i64 * 400 }
}
/// Type into the sheet of shortcuts, from an empty field.
fn typed(s: &mut Shell, q: &str) {
    s.sheet.query = Field::default();
    q.chars().for_each(|c| s.event(Ev::Char(c)));
}
/// Dark or light, whatever this computer has chosen, and another colour with it so that all of it is made anew.
fn lit(s: &mut Shell, dark: bool) {
    s.dark = dark;
    s.message(Msg::Paper(String::new(), Some(crate::theme::oklch(0.6, 0.12, if dark { 265.0 } else { 40.0 }))));
}
fn found(s: &Shell) -> usize {
    s.sheet_lists(&crate::base::shortcuts::words(&s.sheet.query.text), s.sheet.part).0.iter().map(|f| f.0.lines.len()).sum()
}
/// Windows that nobody has, on so many desktops, for the overview. The front one first.
fn made_up(s: &Shell, desks: usize) -> Vec<Win> {
    let app = |n: &str| s.apps.apps.iter().find(|a| a.name == n).map_or_else(|| n.to_string(), |a| a.id.clone());
    let (w, h) = (s.g.w, s.g.h);
    let win = |n: isize, desk: usize, name: &str, title: &str, x: f32, y: f32, wide: f32, tall: f32| -> Win {
        let at: Rect = rect((x * w).round(), (y * h).round(), (wide * w).round(), (tall * h).round());
        Win { h: n, desk: Some(desk), at, title: title.into(), app: app(name) }
    };
    let mut all = vec![
        win(3, 0, "Calculator", "Calculator", 0.66, 0.46, 0.2, 0.46),
        win(1, 0, "Notepad", "What to take to the lake on Sunday, and who brings what of it - Notepad", 0.01, 0.06, 0.48, 0.92),
        win(2, 0, "File Explorer", "Pictures", 0.51, 0.06, 0.48, 0.7),
        win(4, 1, "Terminal", "Terminal", 0.0, 0.04, 1.0, 0.96),
        win(5, 2, "Paint", "A map.png - Paint", 0.1, 0.12, 0.58, 0.68),
        win(6, 2, "Settings", "Settings", 0.42, 0.28, 0.48, 0.66),
    ];
    // More of the same for the others, one to three on each, and some desktops with none.
    for d in 3..desks {
        for k in 0..(d % 4) {
            let (n, at) = (d as isize * 10 + k as isize, 0.04 + 0.2 * k as f32);
            all.push(win(n, d, ["Photos", "Notepad", "Paint"][k], "One more", at, 0.08 + at * 0.5, 0.5, 0.6));
        }
    }
    all.retain(|x| x.desk.is_some_and(|d| d < desks));
    all
}
fn many(s: &mut Shell, desks: usize) {
    let w = made_up(s, desks);
    s.overview_made_up(desks, 0, w);
}
fn point(s: &mut Shell, z: Zone) {
    let at = s.over_spot(z);
    s.over_hand(Ev::Move, at);
}
fn key(s: &mut Shell, k: u16) {
    s.event(Ev::Key(k));
}
const ENTER: u16 = 0x0D;
/// Type into whatever takes letters.
fn write(s: &mut Shell, words: &str) {
    words.chars().for_each(|c| s.event(Ev::Char(c)));
}
/// The words of the list, ticked ones with a mark.
fn listed(s: &Shell) -> Vec<String> {
    s.planner.list.tasks.iter().map(|t| format!("{}{}", if t.done { "x " } else { "" }, t.text)).collect()
}
fn on_disk() -> String {
    std::fs::read_to_string(crate::os::home().join("todo.txt")).unwrap_or_default()
}
/// As somebody would write it with an editor. Only where the tour has a home of its own.
fn file(s: &Shell, text: &str) {
    if s.planner.kept {
        let _ = std::fs::create_dir_all(crate::os::home());
        let _ = std::fs::write(crate::os::home().join("todo.txt"), text);
    }
}
fn line(s: &Shell, n: usize) -> Id {
    Id::Task(s.planner.list.tasks[n].key)
}
fn middle(s: &Shell, id: &Id) -> (f32, f32) {
    s.spots.iter().rev().find(|p| p.0 == *id).map_or((-1.0, -1.0), |p| p.1.middle())
}
/// The pointer at this place, in units.
fn hand(s: &mut Shell, e: fn(i32, i32) -> Ev, at: (f32, f32)) {
    s.over_hand(e, at);
}
/// Windows that nobody has, for the question of what may be lost.
fn windows(titles: &[(&str, &str)], s: &mut Shell) {
    let app = |s: &Shell, n: &str| s.apps.apps.iter().find(|a| a.name == n).map_or_else(|| n.to_string(), |a| a.id.clone());
    s.wins = titles
        .iter()
        .enumerate()
        .map(|(k, (n, t))| Window { id: -(k as isize) - 2, title: t.to_string(), exe: String::new(), app: app(s, n), screen: 0, minimised: false, maximised: false })
        .collect();
}
const ESCAPE: u16 = 0x1B;
const TAB: u16 = 0x09;
const LEFT: u16 = 0x25;
const RIGHT: u16 = 0x27;

fn fits(s: &mut Shell) -> bool {
    s.leaf_end.0 == s.page && (s.leaf_end.1 - s.page_h(s.page)).abs() < 0.5
}
/// A release that is made up, with the notes it might have: none, a few, or more than there is room for.
fn release(notes: usize) -> Release {
    let all = [
        "A list of all shortcuts, one key away",
        "An overview of every desktop",
        "Lighter on memory",
        "Updating from this page, and from the line that installs it, which now also says what is new before it does anything",
        "A menu for a right click in the dock",
        "Names for screen readers",
    ];
    Release { version: Version([0, 2, 0]), notes: all.iter().cycle().take(notes).map(|n| n.to_string()).collect() }
}
/// As if it had come from the thread that asks: on a tour nothing is ever asked.
fn told(s: &mut Shell, step: Step) {
    s.message(Msg::Update(step, false));
}

impl Tour {
    /// All of it, or only the round with this name.
    pub fn new(dir: &str, only: Option<&str>, papers: Option<&str>) -> Self {
        let _ = std::fs::create_dir_all(dir);
        let steps = vec![
            Round("panels"),
            Until(|s| !s.apps.apps.is_empty()),
            Wait(2200),
            Shot("01-rest"),
            Part("search"),
            Now(|s| s.show(Some(Panel::Start))),
            Wait(70),
            Shot("02-search-mid"),
            Wait(700),
            Shot("03-search"),
            Now(|s| ask(s, "se")),
            Wait(600),
            Shot("04-answers"),
            Now(|s| ask(s, "(12+3)*8/2.5")),
            Wait(400),
            Shot("05-sum"),
            Now(|s| s.show(None)),
            Wait(500),
            Part("home"),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(60),
            Shot("06-home-mid"),
            Wait(700),
            Shot("07-home"),
            Part("quick"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(1400),
            Shot("08-quick"),
            Round("pages"),
            Wait(1500),
            Part("pages"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Check("the arrow beside the volume can be clicked", |s| s.poke(&Id::Go(Page::Sound))),
            Wait(60),
            Shot("08-sound-mid"),
            Wait(1200),
            Shot("08-sound"),
            Check("the sound page is as deep as it says", fits),
            Check("back to everything", |s| s.poke(&Id::Back) && s.page == Page::Main),
            Wait(400),
            Check("the page is as deep as it says", fits),
            Check("the gear can be clicked", |s| s.poke(&Id::Go(Page::Look))),
            Wait(600),
            Shot("08-look"),
            Check("the settings are as deep as they say", fits),
            Now(|s| {
                s.poke(&Id::Status(Page::Net));
            }),
            Wait(600),
            Shot("08-net"),
            Check("the network page is as deep as it says", fits),
            Now(|s| s.show(None)),
            Wait(80),
            Shot("09-quick-closing"),
            Wait(400),
            Round("music"),
            Wait(1500),
            Part("music"),
            Music(true),
            Wait(500),
            Now(|s| s.settle()),
            Wait(3300),
            Shot("12-music"),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(900),
            Shot("13-music-home"),
            Check("the next month can be reached", |s| s.poke(&Id::MonthOn)),
            Wait(70),
            Shot("14-month-mid"),
            Now(|s| s.show(None)),
            Wait(400),
            Part("liquid music"),
            Now(|s| s.prefs.music = crate::prefs::Music::Liquid),
            Wait(1200),
            Shot("15-music-liquid"),
            Now(|s| s.prefs.music = crate::prefs::Music::Bars),
            Music(false),
            Wait(900),
            Round("whole"),
            Until(|s| !s.apps.apps.is_empty()),
            Wait(1200),
            Part("tray"),
            Now(|s| {
                let icon = |n: u32, chosen: bool| {
                    // A coloured ball for each, so that a mix-up would be seen.
                    let c = crate::theme::oklch(0.75, 0.13, n as f32 * 47.0);
                    let dot = |i: u32| {
                        let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
                        let a = (15.0 - x.hypot(y)).clamp(0.0, 1.0);
                        [c.b, c.g, c.r, 1.0].map(|v| (v * a * 255.0) as u8)
                    };
                    let picture = Some(Picture { w: 32, h: 32, bgra: (0..32 * 32).flat_map(dot).collect() });
                    Icon { which: Which::Window(n as isize, 0), tip: format!("Program number {n}"), picture, exe: String::new(), hidden: n == 9, chosen }
                };
                s.message(Msg::Tray((0..12).map(|n| icon(n, n < 3)).collect()));
            }),
            Wait(500),
            Shot("20-tray-bar"),
            Check("three icons stand in the bar", |s| {
                (0..3).all(|k| s.spots.iter().any(|p| p.0 == Id::Tray(Which::Window(k, 0)))) && !s.spots.iter().any(|p| p.0 == Id::Tray(Which::Window(4, 0)))
            }),
            Check("the arrow opens the others", |s| s.poke(&Id::Status(Page::Tray))),
            Wait(600),
            Shot("21-tray"),
            Check("they are all there but the hidden one", |s| (3..12).filter(|k| s.spots.iter().any(|p| p.0 == Id::Tray(Which::Window(*k, 0)))).eq([3, 4, 5, 6, 7, 8, 10, 11])),
            Check("that page is as deep as it says", fits),
            Now(|s| s.show(None)),
            Wait(400),
            Part("news"),
            Now(|s| s.message(Msg::Toast(Event::New(note(1, "Ana", "Are you coming to the lake on Sunday? We would leave at nine and be back before it gets dark."))))),
            Wait(80),
            Shot("22-news-mid"),
            Wait(700),
            Shot("22-news"),
            Check("a notification hangs from the bar and takes clicks", |s| s.takes(s.g.w - 200.0, BAR + 40.0)),
            Check("its cross puts it away", |s| s.poke(&Id::Hush)),
            Wait(500),
            Check("and it is gone", |s| !s.takes(s.g.w - 200.0, BAR + 40.0) && s.whole.unseen == 1),
            Now(|s| {
                s.message(Msg::Toast(Event::All(
                    (1..5)
                        .map(|n| note(n, ["Ana", "Build finished", "Mum", "Update ready"][n as usize - 1], "A short text that says what it is about, and then some more."))
                        .collect(),
                )))
            }),
            Wait(400),
            Check("the bell opens the list", |s| s.poke(&Id::Status(Page::News))),
            Wait(700),
            Shot("23-news-list"),
            Check("the list is as deep as it says", fits),
            Check("one can be put away", |s| s.poke(&Id::NoteOff(2)) && s.whole.news.len() == 3),
            Check("or all of them", |s| s.poke(&Id::Clear) && s.whole.news.is_empty()),
            Wait(400),
            Shot("24-news-none"),
            Now(|s| s.show(None)),
            Wait(400),
            Part("switcher"),
            Now(|s| {
                s.on_key(Key::Next);
                s.month = s.whole.switch.as_ref().map_or(0, |w| w.at as i32);
            }),
            Wait(50),
            Check("a quick press shows nothing", |s| s.switch_in.goal == 0.0),
            Wait(80),
            Now(|s| s.on_key(Key::Next)),
            Wait(600),
            Shot("25-switcher"),
            Check("two presses are two steps", |s| s.whole.switch.as_ref().is_some_and(|w| w.at == (s.month as usize + 1) % w.all.len())),
            Now(|s| {
                s.month = 0;
                s.on_key(Key::Cancel);
            }),
            Wait(500),
            Check("Escape changes nothing", |s| s.whole.switch.is_none() && s.pill_d.goal == 0.0),
            Round("motion"),
            Wait(1500),
            Part("back and forth"),
            Now(|s| s.show(Some(Panel::Start))),
            Wait(90),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(90),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(90),
            Now(|s| s.show(Some(Panel::Start))),
            Wait(90),
            Now(|s| s.show(None)),
            Wait(700),
            Part("dock"),
            Now(|s| {
                s.near = true;
                s.mouse = Some((s.g.w / 2.0 - 40.0, s.g.h - 40.0));
                s.settle();
            }),
            Wait(600),
            Shot("10-dock"),
            Now(|s| {
                s.near = false;
                s.mouse = None;
                s.settle();
            }),
            Wait(500),
            Part("only repainting"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(700),
            Now(|s| s.shown_volume.go(0.9)),
            Wait(500),
            Now(|s| s.shown_volume.go(0.1)),
            Wait(500),
            Shot("11-repainted"),
            Now(|s| s.show(None)),
            Wait(500),
            Now(|s| {
                // The computer is never quite idle, and its rings would show that.
                s.sys.measure(false);
                s.cpu.set(0.3);
                s.memory.set(0.5);
            }),
            Wait(300),
            Part("rest"),
            Wait(1500),
            Round("film"),
            Until(|s| !s.apps.apps.is_empty()),
            Wait(1500),
            Film("hover", |s| s.event(Ev::Move((s.g.w / 2.0) as i32, 20)), (700, 0, 520, 80)),
            Now(|s| s.event(Ev::Leave)),
            Film("home", |s| s.show(Some(Panel::Home)), (520, 0, 880, 330)),
            Film("home-out", |s| s.show(None), (520, 0, 880, 330)),
            Film("quick", |s| s.show(Some(Panel::Quick)), (1440, 0, 480, 520)),
            Film("quick-out", |s| s.show(None), (1440, 0, 480, 520)),
            Film("search", |s| s.show(Some(Panel::Start)), (560, 560, 800, 472)),
            Now(|s| s.show(None)),
            Round("hands"),
            Now(|s| s.sys.measure(false)),
            Until(|s| !s.apps.apps.is_empty()),
            Wait(900),
            Part("hands on"),
            Check("nothing taken in the middle at rest", |s| !s.takes(s.g.w / 2.0, s.g.h / 2.0) && s.takes(s.g.w / 2.0, 20.0)),
            Check("the mark can be clicked", |s| s.poke(&Id::Logo)),
            Wait(450),
            Check("search is open and takes clicks", |s| s.open == Some(Panel::Start) && s.takes(s.g.w / 2.0, s.g.h - 200.0) && !s.takes(s.g.w / 2.0, s.g.h / 4.0)),
            Now(|s| "notep".chars().for_each(|c| s.event(Ev::Char(c)))),
            Wait(300),
            Check("typing finds an app first", |s| matches!(s.hits.first().map(|h| &h.what), Some(What::App(_))) && s.sel == Some(0)),
            Now(|s| s.event(Ev::Key(0x26))),
            Check("up goes to the next answer", |s| s.sel == Some(1)),
            Now(|s| s.event(Ev::Key(0x1B))),
            Wait(400),
            Check("Escape closes it", |s| s.open.is_none() && !s.takes(s.g.w / 2.0, s.g.h - 200.0)),
            Check("the pill can be clicked", |s| s.poke(&Id::Island)),
            Wait(400),
            Check("home is open", |s| s.open == Some(Panel::Home) && s.takes(s.g.w / 2.0, 200.0)),
            Check("the next month can be clicked", |s| s.poke(&Id::MonthOn) && s.month == 1),
            Check("the right end can be clicked", |s| s.poke(&Id::Status(Page::Main))),
            Wait(400),
            Check("quick settings took over", |s| s.open == Some(Panel::Quick) && s.takes(s.g.w - 200.0, 200.0) && !s.takes(s.g.w / 2.0, 200.0)),
            Check("the power button opens the session screen", |s| s.poke(&Id::Power) && s.open == Some(Panel::Session)),
            Wait(400),
            Check("shutting down asks first", |s| s.poke(&Id::Off) && !s.quit && s.armed.is_some()),
            Check("a double click is no answer", |s| s.poke(&Id::Off) && !s.quit),
            Wait(3300),
            Check("the question goes away by itself", |s| s.armed.is_none() && !s.quit),
            Check("the right end leads back", |s| s.poke(&Id::Status(Page::Main)) && s.open == Some(Panel::Quick)),
            Wait(400),
            Check("clicked again it closes", |s| s.poke(&Id::Status(Page::Main)) && s.open.is_none()),
            Wait(900),
            Now(|s| s.staged = true),
            Wait(400),
            Check("everything is at rest", |s| !s.restless()),
            Now(|s| s.staged = false),
            Now(|s| s.rebuild_soon(0)),
            Wait(1800),
            Check("it is back after the screen changed", |s| s.takes(s.g.w / 2.0, 20.0) && s.poke(&Id::Logo) && s.open == Some(Panel::Start)),
            Now(|s| s.show(None)),
            Wait(500),
            // Music for a while and nothing else: how much does that cost?
            Round("hum"),
            Until(|s| !s.apps.apps.is_empty()),
            Now(|s| s.humming_only = true),
            Music(true),
            Wait(5000),
            Part("hum"),
            Wait(9000),
            Shot("26-hum"),
            // The dock follows the hand all the same.
            Now(|s| {
                s.near = true;
                s.settle();
            }),
            Wait(700),
            Now(|s| {
                let k = s.monitor.scale;
                s.event(Ev::Move((s.g.w / 2.0 * k) as i32, ((s.g.h - 40.0) * k) as i32));
            }),
            Wait(700),
            Check("icons grow under the pointer while music plays", |s| s.slots.iter().any(|i| i.size.goal > 1.2)),
            Now(|s| {
                let k = s.monitor.scale;
                s.event(Ev::Move((s.g.w / 2.0 * k) as i32 + 9, ((s.g.h - 40.0) * k) as i32));
            }),
            Check("and they follow a small step at once", |s| s.busy()),
            Now(|s| s.event(Ev::Leave)),
            Wait(700),
            Check("and shrink again when it leaves", |s| s.slots.iter().all(|i| i.size.x == 1.0)),
            // Nothing at all for a while: how much does that cost?
            Round("idle"),
            Until(|s| !s.apps.apps.is_empty()),
            Wait(9000),
            Part("idle"),
            Wait(10000),
            // And how quick is it when somebody comes back?
            Part("opening quick"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(700),
            Now(|s| s.show(None)),
            Wait(500),
            Part("opening search"),
            Now(|s| s.show(Some(Panel::Start))),
            Wait(700),
            Round("sheet"),
            Until(|s| !s.apps.apps.is_empty()),
            Dress("tide"),
            Now(|s| lit(s, true)),
            Wait(1500),
            Part("sheet"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Shot("30-sheet-button"),
            Check("the button in quick settings opens the sheet", |s| s.poke(&Id::Sheet) && s.open == Some(Panel::Sheet)),
            Wait(80),
            Shot("31-sheet-mid"),
            Wait(900),
            Shot("32-sheet"),
            Check("Suave's half is all there without scrolling", |s| s.sheet.part == 0 && s.sheet_most() == 0.0),
            Check("it takes clicks, and what is below it does not", |s| s.takes(s.g.w / 2.0, BAR + s.sheet_h() - 20.0) && !s.takes(s.g.w / 2.0, BAR + s.sheet_h() + 40.0)),
            Check("Enter does nothing", |s| {
                s.event(Ev::Key(0x0D));
                s.open == Some(Panel::Sheet) && s.sheet.query.is_empty()
            }),
            // Said when Suave only runs beside the taskbar, which a tour is not.
            Now(|s| {
                s.sheet.beside = true;
                s.settle();
            }),
            Wait(600),
            Shot("46-sheet-beside"),
            Now(|s| {
                s.sheet.beside = false;
                s.settle();
            }),
            Wait(500),
            Check("the other name can be clicked", |s| s.poke(&Id::Half(1)) && s.sheet.part == 1),
            Wait(70),
            Shot("33-sheet-turning"),
            Wait(900),
            Shot("34-sheet-windows"),
            Check("that half is longer than the screen", |s| s.sheet_most() > 0.0),
            Now(|s| s.event(Ev::Wheel(-600, (s.g.w * s.monitor.scale / 2.0) as i32, (400.0 * s.monitor.scale) as i32))),
            Wait(600),
            Shot("35-sheet-scrolled"),
            Now(|s| s.event(Ev::Wheel(-12000, (s.g.w * s.monitor.scale / 2.0) as i32, (400.0 * s.monitor.scale) as i32))),
            Wait(600),
            Shot("36-sheet-end"),
            Check("the wheel stops at the end", |s| (s.sheet.scroll.x - s.sheet_most()).abs() < 0.5),
            Now(|s| typed(s, "desk")),
            Wait(500),
            Shot("37-sheet-found"),
            Check("typing searches both halves, from the top", |s| found(s) > 4 && s.sheet.scroll.x == 0.0),
            Now(|s| typed(s, "win shift")),
            Wait(400),
            Shot("38-sheet-keys"),
            Now(|s| typed(s, "ctrl")),
            Wait(400),
            Shot("39-sheet-many"),
            Now(|s| typed(s, "no such thing")),
            Wait(400),
            Shot("40-sheet-none"),
            Check("nothing is found and it says so", |s| found(s) == 0 && s.sheet_most() == 0.0),
            Check("Escape closes it", |s| {
                s.event(Ev::Key(0x1B));
                s.open.is_none()
            }),
            Wait(600),
            Check("and nothing of it takes clicks", |s| !s.takes(s.g.w / 2.0, 300.0)),
            Check("Win+/ opens it, empty again", |s| {
                s.on_key(Key::Sheet);
                s.open == Some(Panel::Sheet) && s.sheet.query.is_empty()
            }),
            Wait(700),
            Now(|s| s.event(Ev::Key(0x09))),
            Wait(600),
            Check("Tab goes to the other half", |s| s.sheet.part == 0),
            Check("and Win+/ closes it", |s| {
                s.on_key(Key::Sheet);
                s.open.is_none()
            }),
            Wait(500),
            Now(|s| lit(s, false)),
            Wait(900),
            Now(|s| s.on_key(Key::Sheet)),
            Wait(900),
            Shot("41-sheet-light"),
            Now(|s| {
                s.poke(&Id::Half(1));
            }),
            Wait(900),
            Shot("42-sheet-light-windows"),
            Now(|s| typed(s, "snip")),
            Wait(400),
            Shot("43-sheet-light-found"),
            Check("a click beside it closes it", |s| {
                let y = (s.g.h * s.monitor.scale / 2.0) as i32;
                for e in [Ev::Move(30, y), Ev::Press(crate::win::Button::Left, 30, y), Ev::Release(crate::win::Button::Left, 30, y)] {
                    s.event(e);
                }
                s.open.is_none()
            }),
            Wait(500),
            // As on a screen of 1280 by 720, which 1920 by 1080 is at 150 %. The picture has it in its corner.
            Now(|s| {
                (s.g.w, s.g.h) = (1280.0, 720.0);
                s.sheet.part = 0;
                lit(s, true);
                s.settle();
            }),
            Wait(700),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Now(|s| {
                s.poke(&Id::Sheet);
            }),
            Wait(120),
            Shot("44-sheet-small-mid"),
            Wait(900),
            Shot("45-sheet-small"),
            Check("on a small screen it still fits", |s| s.sheet_h() <= s.g.h - BAR && s.sheet_w() <= s.g.w),
            Now(|s| {
                s.show(None);
                (s.g.w, s.g.h) = (s.stage.2 as f32 / s.monitor.scale, s.stage.3 as f32 / s.monitor.scale);
                s.settle();
            }),
            Round("overview"),
            Until(|s| !s.apps.apps.is_empty()),
            Now(|s| {
                s.staged = true;
                s.wins.clear();
                s.tasks.clear();
                s.slots.clear();
                s.sys.measure(false);
                s.cpu.set(0.24);
                s.memory.set(0.42);
                s.wear(true);
            }),
            Dress("dusk"),
            Wait(1500),
            Part("overview"),
            Now(|s| many(s, 3)),
            Wait(70),
            Shot("40-over-mid"),
            Wait(900),
            Shot("41-over"),
            Check("three desktops and the button for one more", |s| {
                (0..3).all(|i| s.over_spot(Zone::Desk(i)).0 > 0.0) && s.over_spot(Zone::Desk(3)).0 < 0.0 && s.over_spot(Zone::Add).0 > 0.0
            }),
            Check("every click is for it", |s| s.takes(3.0, s.g.h / 2.0) && s.takes(s.g.w / 2.0, s.g.h - 3.0)),
            // Saving the picture asked for one more.
            Wait(300),
            Check("standing open, nothing runs", |s| !s.restless()),
            Now(|s| point(s, Zone::Window(2, 0))),
            Wait(300),
            Shot("42-over-hover"),
            Check("the cross closes the window", |s| s.poke(&Id::Over(Zone::Close(2, 0))) && s.over.as_ref().is_some_and(|o| o.wins.iter().all(|w| w.h != 2))),
            Wait(200),
            Check("the middle button closes one too", |s| {
                let at = s.over_spot(Zone::Window(3, 0));
                s.over_hand(|x, y| Ev::Press(Button::Middle, x, y), at);
                s.over_hand(|x, y| Ev::Release(Button::Middle, x, y), at);
                s.over.as_ref().is_some_and(|o| o.wins.iter().all(|w| w.h != 3))
            }),
            Wait(200),
            Now(|s| {
                let (from, to) = (s.over_spot(Zone::Window(1, 0)), s.over_spot(Zone::Desk(2)));
                s.over_hand(|x, y| Ev::Press(Button::Left, x, y), from);
                s.over_hand(Ev::Move, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
                s.over_hand(Ev::Move, (to.0, to.1 - 60.0));
            }),
            Wait(300),
            Shot("43-over-drag"),
            Now(|s| {
                let to = s.over_spot(Zone::Desk(2));
                s.over_hand(|x, y| Ev::Release(Button::Left, x, y), (to.0, to.1 - 60.0));
            }),
            Wait(60),
            Shot("44-over-falling"),
            Wait(600),
            Shot("44-over-dropped"),
            Check("a pulled window is on the other desktop", |s| s.over.as_ref().is_some_and(|o| o.wins[0].h == 1 && o.wins[0].desk == Some(2))),
            Check("the button makes a desktop", |s| s.poke(&Id::Over(Zone::Add)) && s.over.as_ref().is_some_and(|o| o.desks == 4) && s.desks.0 == 4),
            Wait(60),
            Shot("45-over-added-mid"),
            Wait(600),
            Shot("45-over-added"),
            Now(|s| point(s, Zone::Desk(3))),
            Wait(250),
            Shot("45-over-cross"),
            Check("its cross removes a desktop", |s| s.poke(&Id::Over(Zone::Remove(3))) && s.over.as_ref().is_some_and(|o| o.desks == 3)),
            Wait(600),
            Check("arrows choose a desktop", |s| {
                key(s, LEFT);
                s.over.as_ref().is_some_and(|o| o.sel == 1)
            }),
            Wait(200),
            Shot("46-over-chosen"),
            Now(|s| key(s, ENTER)),
            Wait(70),
            Shot("46-over-into"),
            Wait(700),
            Check("Enter goes there and nothing is left", |s| s.over.is_none() && s.desks.1 == 1 && !s.takes(3.0, s.g.h / 2.0)),
            Check("the middle button on the desktops opens it", |s| {
                let Some(r) = s.spots.iter().find(|p| p.0 == Id::Desk(0)).map(|p| p.1) else { return false };
                s.over_hand(|x, y| Ev::Press(Button::Middle, x, y), r.middle());
                s.over_hand(|x, y| Ev::Release(Button::Middle, x, y), r.middle());
                s.over_up()
            }),
            Now(|s| {
                s.over_drop();
                many(s, 3);
            }),
            Wait(800),
            Check("typing starts the search", |s| {
                s.event(Ev::Char('n'));
                s.open == Some(Panel::Start) && s.query.text == "n" && s.over_up()
            }),
            Wait(700),
            Shot("47-over-search"),
            Check("Escape goes back to the desktops", |s| {
                key(s, ESCAPE);
                s.open.is_none() && s.over_up()
            }),
            Wait(500),
            Check("and once more leaves", |s| {
                key(s, ESCAPE);
                !s.over_up()
            }),
            Wait(700),
            Check("and then nothing is left", |s| s.over.is_none() && !s.takes(3.0, s.g.h / 2.0) && !s.restless()),
            Now(|s| many(s, 11)),
            Wait(900),
            Now(|s| {
                key(s, RIGHT);
                key(s, RIGHT);
                key(s, TAB);
            }),
            Wait(300),
            Shot("48-over-many"),
            Check("Tab picks a window of the chosen desktop", |s| s.over.as_ref().is_some_and(|o| o.sel == 2 && o.pick.is_some())),
            Now(|s| s.over_drop()),
            Now(|s| s.overview_made_up(1, 0, vec![])),
            Wait(900),
            Shot("49-over-empty"),
            Now(|s| {
                s.over_drop();
                s.wear(false);
            }),
            Wait(900),
            Now(|s| many(s, 3)),
            Wait(80),
            Shot("50-over-light-mid"),
            Wait(900),
            Now(|s| point(s, Zone::Window(1, 0))),
            Wait(300),
            Shot("50-over-light"),
            Now(|s| s.overview()),
            Wait(700),
            Check("asked again it goes away", |s| s.over.is_none()),
            Now(|s| s.wear(true)),
            Wait(600),
            Round("update"),
            Until(|s| !s.apps.apps.is_empty()),
            Dress("dusk"),
            Wait(1500),
            Part("about"),
            Now(|s| {
                // As the installed copy sees it.
                s.newer.installed = true;
                s.show(Some(Panel::Quick));
            }),
            Wait(900),
            Check("the gear leads to the settings", |s| s.poke(&Id::Go(Page::Look))),
            Wait(600),
            Shot("30-look"),
            Check("About can be opened from there", |s| s.poke(&Id::Go(Page::About))),
            Wait(70),
            Shot("31-about-mid"),
            Wait(900),
            Shot("31-about"),
            Check("the page is as deep as it says", fits),
            Check("nothing is asked by itself", |s| !s.prefs.update_daily && s.newer.step == Step::Rest),
            Check("looking can be asked for", |s| s.poke(&Id::Update) && s.newer.step == Step::Looking),
            Wait(500),
            Shot("32-looking"),
            Check("a second click does not ask twice", |s| !s.poke(&Id::Update)),
            Now(|s| told(s, Step::Out(release(3)))),
            Wait(70),
            Shot("33-out-mid"),
            Wait(900),
            Shot("33-out"),
            Check("a newer one makes the page deeper, as it says", fits),
            Check("the button updates", |s| s.poke(&Id::Update) && matches!(s.newer.step, Step::Fetching(_, 0))),
            Now(|s| told(s, Step::Fetching(release(3), 45))),
            Wait(700),
            Shot("34-fetching"),
            Check("while it comes there is nothing to click", |s| !s.spots.iter().any(|p| p.0 == Id::Update) && fits(s)),
            Now(|s| told(s, Step::Starting(release(3)))),
            Wait(700),
            Shot("35-installing"),
            Now(|s| told(s, Step::Failed(Some(release(3)), "Your virus scanner blocks the new one."))),
            Wait(700),
            Shot("36-failed"),
            Check("what failed can be tried again", |s| fits(s) && s.spots.iter().any(|p| p.0 == Id::Update)),
            Now(|s| told(s, Step::Out(release(4)))),
            Wait(800),
            Shot("37-long-line"),
            Check("a long line does not make the page deeper", fits),
            Now(|s| told(s, Step::Out(release(9)))),
            Wait(800),
            Shot("37-long"),
            Check("a long list stays short", fits),
            Now(|s| told(s, Step::Out(release(0)))),
            Wait(700),
            Shot("38-no-notes"),
            Now(|s| told(s, Step::Newest)),
            Wait(700),
            Shot("39-newest"),
            Check("the day's look can be chosen", |s| s.poke(&Id::Set(DAILY, 0)) && s.prefs.update_daily),
            Wait(500),
            Shot("40-daily"),
            Check("and taken back", |s| s.poke(&Id::Set(DAILY, 0)) && !s.prefs.update_daily),
            Now(|s| {
                s.newer.installed = false;
                told(s, Step::Out(release(2)));
            }),
            Wait(700),
            Shot("41-not-installed"),
            Now(|s| {
                s.newer.installed = true;
                told(s, Step::Out(release(3)));
                s.dark = false;
                s.recolour();
            }),
            Wait(1200),
            Shot("42-light-out"),
            Now(|s| told(s, Step::Fetching(release(3), 62))),
            Wait(700),
            Shot("43-light-fetching"),
            Now(|s| told(s, Step::Out(release(3)))),
            Wait(500),
            Check("back leads to the settings", |s| s.poke(&Id::Back) && s.page == Page::Look),
            Wait(600),
            Shot("44-light-look"),
            Check("and from there to everything", |s| s.poke(&Id::Back) && s.page == Page::Main),
            Wait(600),
            Shot("45-light-main"),
            Now(|s| {
                s.dark = true;
                s.recolour();
            }),
            Wait(1200),
            Shot("46-main"),
            Now(|s| {
                told(s, Step::Rest);
                s.show(None);
            }),
            Wait(500),
            Round("home"),
            Until(|s| !s.apps.apps.is_empty()),
            Now(|s| {
                s.staged = true;
                s.wins.clear();
                s.tasks.clear();
                s.slots.clear();
                s.sys.measure(false);
                s.cpu.set(0.24);
                s.memory.set(0.42);
                s.ending.hibernate = Some(true);
                s.wear(true);
            }),
            Dress("dusk"),
            Music(true),
            Wait(1500),
            Part("home pages"),
            // The list in its file, in a home of its own: the list of whoever sits here is not touched.
            Now(|s| {
                s.planner.kept = std::env::var_os("SUAVE_HOME").is_some();
                s.planner.loaded = !s.planner.kept;
                file(s, "- [ ] by hand\n- [x] done\n");
                s.add_task("early");
            }),
            Wait(300),
            Check("what was added before the file was read goes after what is in it", |s| !s.planner.kept || listed(s) == ["by hand", "early", "x done"]),
            Wait(900),
            Check("and is written down", |s| !s.planner.kept || on_disk() == "- [ ] by hand\n- [ ] early\n- [x] done\n"),
            Now(|s| {
                file(s, "- [ ] by hand, later\n");
                s.show(Some(Panel::Home));
            }),
            Wait(800),
            Check("what was changed in the file since then is seen", |s| !s.planner.kept || listed(s) == ["by hand, later"]),
            Now(|s| {
                s.show(None);
                file(s, "- [ ] by hand again\n");
                s.add_task("from the search");
            }),
            Wait(1200),
            Check("and stays when something is added", |s| !s.planner.kept || on_disk() == "- [ ] by hand again\n- [ ] from the search\n"),
            Now(|s| {
                s.planner.kept = false;
                s.planner.list = List::default();
                s.planner.reflow();
                s.whole.now = None;
                s.settle();
            }),
            Wait(600),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(800),
            Shot("60-month"),
            Check("the rail leads to the list", |s| s.poke(&Id::Rail(1)) && s.planner.page == 1),
            Wait(70),
            Shot("61-turning"),
            Wait(700),
            Shot("62-list-empty"),
            Check("an empty list has nothing to clear", |s| !s.spots.iter().any(|p| p.0 == Id::ClearDone)),
            Now(|s| write(s, "Buy milk")),
            Wait(300),
            Shot("63-list-typing"),
            Check("Enter adds it", |s| {
                key(s, ENTER);
                listed(s) == ["Buy milk"] && s.planner.field.is_empty()
            }),
            Check("Escape first empties the field", |s| {
                write(s, "x");
                key(s, ESCAPE);
                s.open == Some(Panel::Home) && s.planner.field.is_empty()
            }),
            Now(|s| {
                for t in ["Call Ana about Sunday", "Water the plants", "A line so long that it cannot fit beside its circle and ends in dots"] {
                    write(s, t);
                    key(s, ENTER);
                }
            }),
            Wait(600),
            Shot("64-list"),
            Check("a click ticks it", |s| {
                let first = line(s, 0);
                s.poke(&first) && s.planner.list.tasks.iter().any(|t| t.done)
            }),
            Wait(90),
            Shot("65-ticking"),
            Wait(700),
            Shot("66-ticked"),
            Check("the ticked one went to the end", |s| listed(s).last().is_some_and(|l| l == "x Buy milk")),
            Check("and the light stayed with the pointer", |s| s.hot == Some(line(s, 0))),
            Now(|s| {
                let from = middle(s, &line(s, 0));
                hand(s, |x, y| Ev::Press(Button::Left, x, y), from);
                hand(s, Ev::Move, (from.0, from.1 + 20.0));
                hand(s, Ev::Move, (from.0, from.1 + 62.0));
            }),
            Wait(100),
            Shot("67-pulling"),
            Now(|s| {
                let at = s.mouse.unwrap_or_default();
                hand(s, |x, y| Ev::Release(Button::Left, x, y), at);
            }),
            Wait(600),
            Shot("68-pulled"),
            Check("a pulled line takes its new place and is not ticked", |s| listed(s)[2] == "Call Ana about Sunday" && !s.planner.list.tasks[2].done),
            Now(|s| {
                let at = middle(s, &line(s, 1));
                hand(s, Ev::Move, at);
            }),
            Wait(300),
            Shot("69-cross"),
            Check("its cross takes it away", |s| {
                let cross = Id::TaskOff(s.planner.list.tasks[1].key);
                s.poke(&cross) && s.planner.list.tasks.len() == 3
            }),
            Now(|s| {
                s.event(Ev::Leave);
                for n in 1..15 {
                    write(s, &format!("Thing number {n}"));
                    key(s, ENTER);
                }
            }),
            Wait(700),
            Shot("70-list-long"),
            Check("what was added is in sight", |s| s.planner.scroll.x > 0.0),
            Now(|s| {
                let at = middle(s, &Id::NewTask);
                let at = (at.0, at.1 - 60.0);
                s.event(Ev::Wheel(2400, (at.0 * s.monitor.scale) as i32, (at.1 * s.monitor.scale) as i32));
            }),
            Wait(600),
            Check("the wheel turns it back", |s| s.planner.scroll.x == 0.0),
            Now(|s| {
                let from = middle(s, &line(s, 0));
                hand(s, |x, y| Ev::Press(Button::Left, x, y), from);
                hand(s, Ev::Move, (from.0, from.1 + 30.0));
                hand(s, Ev::Move, (from.0, s.planner.top + crate::planner::VIEW + 12.0));
            }),
            Wait(500),
            Shot("98-pulled-past"),
            Check("a hand past the edge takes the list along, line by line", |s| s.planner.scroll.x > 60.0 && s.planner.scroll.x < s.planner.most_scroll()),
            Wait(1200),
            Check("up to its end", |s| s.planner.scroll.x == s.planner.most_scroll() && listed(s)[15] == "Water the plants"),
            Now(|s| {
                let at = s.mouse.unwrap_or_default();
                hand(s, |x, y| Ev::Release(Button::Left, x, y), at);
                s.planner.scroll.go(0.0);
            }),
            Wait(600),
            Now(|s| {
                let at = middle(s, &line(s, 2));
                s.event(Ev::Wheel(-240, (at.0 * s.monitor.scale) as i32, (at.1 * s.monitor.scale) as i32));
            }),
            Wait(600),
            Shot("71-list-scrolled"),
            Check("the ticked ones can be cleared", |s| s.poke(&Id::ClearDone) && !s.planner.list.tasks.iter().any(|t| t.done)),
            Now(|s| {
                while s.add_task("One more") {}
                write(s, "One too many");
                key(s, ENTER);
            }),
            Wait(700),
            Shot("98-list-full"),
            Check("what finds no room stays in the field", |s| s.planner.field.text == "One too many" && s.planner.list.full()),
            Now(|s| {
                key(s, ESCAPE);
                s.planner.unread = true;
            }),
            Wait(100),
            Shot("98-list-unread"),
            Now(|s| {
                s.planner.unread = false;
                s.planner.list.tasks.truncate(16);
                s.planner.reflow();
                s.planner.scroll.go(0.0);
            }),
            Check("Tab goes on to the timer", |s| {
                key(s, TAB);
                s.planner.page == 2
            }),
            Wait(700),
            Shot("72-timer"),
            Check("a length is one click", |s| s.poke(&Id::Preset(300)) && s.planner.set == 300),
            Check("or typed", |s| {
                write(s, "15");
                s.planner.set == 900
            }),
            Check("and a step more or less", |s| s.poke(&Id::Plus) && s.planner.set == 960 && s.poke(&Id::Minus) && s.planner.set == 900),
            Wait(400),
            Shot("73-timer-set"),
            Check("start", |s| s.poke(&Id::Primary) && s.planner.timer.is_some_and(|t| t.running())),
            Wait(2400),
            Shot("74-timer-running"),
            Check("it counts down", |s| s.planner.drawn.1.starts_with("14:5")),
            Check("a minute more", |s| s.poke(&Id::Longer(60)) && s.planner.timer.is_some_and(|t| t.total.as_secs() == 960)),
            Check("pause", |s| s.poke(&Id::Primary) && s.planner.timer.is_some_and(|t| !t.running())),
            Wait(400),
            Shot("75-timer-paused"),
            Check("go on", |s| s.poke(&Id::Primary) && s.planner.timer.is_some_and(|t| t.running())),
            Now(|s| {
                s.show(None);
            }),
            Music(false),
            Wait(900),
            Shot("76-pill-timer"),
            Check("the pill shows it", |s| s.tick_now(Instant::now()).is_some() && s.spots.iter().any(|p| p.0 == Id::Tick)),
            // Saving the picture asked for one more.
            Wait(2000),
            Check("at rest but for the seconds", |s| !s.busy()),
            Part("counting"),
            Wait(10000),
            Part("home pages"),
            Shot("77-pill-later"),
            Check("a click on it leads to the timer", |s| s.poke(&Id::Tick) && s.open == Some(Panel::Home) && s.planner.page == 2 && !s.planner.stop),
            Wait(700),
            Check("the cross stops it", |s| s.poke(&Id::Reset) && s.planner.timer.is_none()),
            Now(|s| {
                s.show(None);
            }),
            Wait(600),
            Part("time is up"),
            Now(|s| s.start_timer(2)),
            Wait(2600),
            Shot("78-time-up"),
            Check("the end says so, once so far", |s| s.planner.rung == 1 && s.whole.now.as_ref().is_some_and(|n| n.0.title == "Time is up")),
            Wait(17500),
            Check("and at most thrice", |s| s.planner.rung == 3 && s.whole.now.is_some()),
            Check("a click on it opens the timer", |s| s.poke(&Id::News) && s.open == Some(Panel::Home) && s.planner.page == 2),
            Wait(800),
            Shot("79-timer-done"),
            Check("seen, it is quiet", |s| s.whole.now.is_none() && s.poke(&Id::Primary) && s.planner.timer.is_none()),
            Check("the stopwatch", |s| s.poke(&Id::Counting(true)) && s.poke(&Id::Primary) && s.planner.watch.running()),
            Wait(1300),
            Check("a lap", |s| s.poke(&Id::Lap) && s.planner.watch.laps.len() == 1),
            Wait(900),
            Shot("80-stopwatch"),
            Check("stop and back to nothing", |s| s.poke(&Id::Primary) && !s.planner.watch.running() && s.poke(&Id::Reset) && !s.planner.watch.used()),
            Check("back to the month", |s| s.poke(&Id::Rail(0)) && s.planner.page == 0),
            Now(|s| s.show(None)),
            Wait(600),
            Part("asked in the search"),
            Now(|s| {
                s.show(Some(Panel::Start));
                ask(s, "timer 10");
            }),
            Wait(700),
            Shot("81-search-timer"),
            Check("the search offers a timer first", |s| s.hits.first().is_some_and(|h| h.what == What::Timer(600))),
            Check("Enter starts it", |s| {
                key(s, ENTER);
                s.open.is_none() && s.planner.timer.is_some_and(|t| t.total.as_secs() == 600)
            }),
            // Or the panel would never have moved, and the picture could be an old one.
            Wait(600),
            Now(|s| s.planner.timer = None),
            Wait(50),
            Shot("98-pill-leaving"),
            Wait(600),
            Check("the pill has closed behind the timer", |s| s.planner.faded.is_none() && !s.busy()),
            Now(|s| {
                s.show(Some(Panel::Start));
                ask(s, "todo buy bread");
            }),
            Wait(700),
            Shot("82-search-todo"),
            Check("and adds to the list", |s| {
                key(s, ENTER);
                listed(s).contains(&"buy bread".to_string()) && s.open.is_none()
            }),
            Wait(900),
            Shot("83-added"),
            Wait(3000),
            Part("session"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Shot("84-quick"),
            Check("the power button opens the session screen", |s| s.poke(&Id::Power) && s.open == Some(Panel::Session)),
            Wait(70),
            Shot("85-session-mid"),
            Wait(900),
            Shot("86-session"),
            Check("it opens on Lock, and takes clicks only where it is", |s| {
                s.ending.sel == 0 && s.takes(s.g.w / 2.0, BAR + 60.0) && !s.takes(s.g.w / 2.0, BAR + s.session_h() + 40.0)
            }),
            Check("arrows choose", |s| {
                (0..3).for_each(|_| key(s, RIGHT));
                s.ending.sel == 3 && s.choices()[3] == Id::Hibernate
            }),
            Check("Enter asks first", |s| {
                key(s, ENTER);
                s.armed.as_ref().is_some_and(|a| a.0 == Id::Hibernate)
            }),
            Wait(300),
            Shot("87-session-asked"),
            Check("another one takes the question back", |s| {
                key(s, RIGHT);
                s.armed.is_none()
            }),
            Check("a second Enter too soon is no answer", |s| {
                key(s, ENTER);
                key(s, ENTER);
                s.armed.is_some()
            }),
            Wait(800),
            Check("a later one is, and a tour ends nothing", |s| {
                key(s, ENTER);
                s.armed.is_none() && s.open == Some(Panel::Session) && !s.quit
            }),
            Check("Escape closes it", |s| {
                key(s, ESCAPE);
                s.open.is_none()
            }),
            Wait(600),
            Now(|s| {
                windows(&[("Notepad", "*Shopping - Notepad"), ("Paint", "● A map.png - Paint"), ("Settings", "Settings")], s);
                s.show(Some(Panel::Session));
            }),
            Wait(900),
            Shot("88-session-unsaved"),
            Check("it says who may lose something", |s| s.ending.warning.as_deref() == Some("Notepad and Paint may have unsaved work")),
            Now(|s| {
                s.show(None);
                s.wins.clear();
            }),
            Wait(600),
            Part("colour"),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Check("the picker takes the panel away", |s| s.poke(&Id::Pick) && s.open.is_none() && s.picking),
            Wait(600),
            Loupe("89-loupe", (0.62, 0.55)),
            Now(|s| s.message(Msg::Picked(Some(([58, 123, 213], true))))),
            Wait(700),
            Shot("90-picked"),
            Check("what was copied is said", |s| s.whole.now.as_ref().is_some_and(|n| n.0.title == "#3A7BD5 copied")),
            Wait(4200),
            Part("light"),
            Now(|s| {
                s.planner.page = 1;
                s.planner.list = List::default();
                for t in ["Buy milk", "Call Ana about Sunday", "Water the plants", "Book the boat"] {
                    s.add_task(t);
                }
                let key = s.planner.list.tasks[1].key;
                s.planner.list.toggle(key);
                s.planner.reflow();
                s.wear(false);
            }),
            Dress("tide"),
            Wait(900),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(900),
            Shot("91-light-list"),
            Now(|s| key(s, TAB)),
            Wait(600),
            Check("a timer in the light", |s| s.poke(&Id::Primary) && s.planner.timer.is_some()),
            Wait(1700),
            Shot("92-light-timer"),
            Now(|s| s.show(None)),
            Wait(900),
            Shot("93-light-pill"),
            Now(|s| {
                windows(&[("Notepad", "*Shopping - Notepad")], s);
                s.show(Some(Panel::Session));
            }),
            Wait(900),
            Shot("94-light-session"),
            Now(|s| {
                s.show(None);
                s.wins.clear();
            }),
            Wait(600),
            Loupe("95-light-loupe", (0.985, 0.97)),
            // As on a screen of 1280 by 720, which 1920 by 1080 is at 150 %. The picture has it in its corner.
            Now(|s| {
                (s.g.w, s.g.h) = (1280.0, 720.0);
                s.wear(true);
                s.planner.page = 0;
                s.settle();
            }),
            Wait(900),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(900),
            Shot("96-small-home"),
            Now(|s| s.show(Some(Panel::Session))),
            Wait(900),
            Shot("97-small-session"),
            Check("both fit a small screen", |s| s.session_w() < s.g.w - 40.0 && crate::shell::HOME_W < s.g.w - 40.0),
            Now(|s| {
                s.show(None);
                (s.g.w, s.g.h) = (s.stage.2 as f32 / s.monitor.scale, s.stage.3 as f32 / s.monitor.scale);
                s.planner.timer = None;
                s.wear(true);
                s.settle();
            }),
            Wait(1500),
            Check("and then everything is at rest", |s| !s.restless()),
            Round("show"),
            Now(|s| {
                s.staged = true;
                s.wins.clear();
                s.tasks.clear();
                s.slots.clear();
                s.sys.measure(false);
                s.cpu.set(0.24);
                s.memory.set(0.42);
            }),
            Until(|s| !s.apps.apps.is_empty()),
            Dress("dusk"),
            Music(true),
            Now(|s| s.settle()),
            Wait(1800),
            Shot("bar"),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(900),
            Shot("home"),
            Film("shut", |s| s.show(None), (480, 0, 960, 340)),
            Wait(600),
            Film("open", |s| s.show(Some(Panel::Home)), (480, 0, 960, 340)),
            Wait(600),
            Film("across", |s| s.show(Some(Panel::Quick)), (480, 0, 1440, 460)),
            Music(false),
            Now(|s| s.show(None)),
            Dress("tide"),
            Wait(900),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(1500),
            Shot("quick"),
            Now(|s| {
                s.poke(&Id::Go(Page::Look));
            }),
            Wait(700),
            Shot("look"),
            Now(|s| s.show(None)),
            Dress("iris"),
            Wait(900),
            Now(|s| {
                s.show(Some(Panel::Start));
                ask(s, "(12+3)*8/2.5");
            }),
            Wait(700),
            Shot("sum"),
            Now(|s| s.show(None)),
            Dress("moss"),
            Now(|s| {
                let say = [
                    ("Ana", "The lake on Sunday? We would leave at nine."),
                    ("Build finished", "Everything passed, in two minutes and ten seconds."),
                    ("Update ready", "It will be there the next time you start."),
                ];
                s.message(Msg::Toast(Event::All(say.iter().enumerate().map(|(n, (a, b))| note(n as u32 + 1, a, b)).collect())));
            }),
            Wait(900),
            Now(|s| {
                s.poke(&Id::Status(Page::News));
            }),
            Wait(900),
            Shot("news"),
            Now(|s| s.show(None)),
            Dress("dusk"),
            Wait(500),
            Now(|s| {
                let usual = ["File Explorer", "Terminal", "Notepad", "Calculator", "Paint", "Photos", "Settings"];
                s.tasks = usual
                    .iter()
                    .filter_map(|n| s.apps.apps.iter().find(|a| a.name == *n))
                    .enumerate()
                    .map(|(k, a)| crate::row::App { id: a.id.clone(), windows: if k < 3 { vec![-1] } else { vec![] } })
                    .collect();
                s.make_room(&s.tasks.clone());
                for id in s.tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>() {
                    s.want(&id);
                }
                s.near = true;
                s.settle();
            }),
            Wait(1500),
            Now(|s| {
                s.mouse = Some((s.g.w / 2.0 - 40.0, s.g.h - 40.0));
                s.touch();
            }),
            Wait(700),
            Shot("dock"),
        ];
        let mut round = "";
        let mut steps: Vec<Do> = steps
            .into_iter()
            .filter(|d| {
                if let Round(r) = d {
                    round = r;
                }
                // That one is only for those who ask for it.
                only.map_or(!["show", "hum", "idle"].contains(&round), |o| o == round)
            })
            .collect();
        steps.push(Now(|s| s.quit = true));
        Self {
            dir: dir.into(),
            papers: papers.unwrap_or_default().into(),
            steps: steps.into_iter(),
            until: Instant::now(),
            due: None,
            back: None,
            part: "start",
            music: None,
            checks: vec![],
            frames: vec![],
        }
    }
    pub fn patience(&self) -> u32 {
        self.until.saturating_duration_since(Instant::now()).as_millis() as u32 + 1
    }
    pub fn step(&mut self, s: &mut Shell) {
        if let Some(t) = self.music {
            let at = t.elapsed().as_secs_f32();
            for (k, l) in s.levels.iter_mut().enumerate() {
                let k = k as f32;
                let beat = (1.0 - (at * 2.0).fract()).powi(3) * (-k / 6.0).exp();
                l.go((0.28 + 0.24 * (k * 0.7 + at * 5.0).sin() + 0.16 * (k * 1.9 - at * 8.0).sin() + 0.6 * beat).clamp(0.0, 1.0));
            }
        }
        while Instant::now() >= self.until {
            if let Some((f, end)) = self.due {
                if !f(s) && Instant::now() < end {
                    self.until = Instant::now() + Duration::from_millis(50);
                    return;
                }
                self.due = None;
            }
            match self.steps.next() {
                Some(Wait(ms)) => self.until = Instant::now() + Duration::from_millis(ms),
                Some(Until(f)) => self.due = Some((f, Instant::now() + Duration::from_secs(20))),
                Some(Now(f)) => f(s),
                Some(Part(p)) => self.part = p,
                Some(Music(on)) => {
                    self.music = on.then(Instant::now);
                    s.message(Msg::Track(on.then(|| Track {
                        app: String::new(),
                        title: "A quiet place to land".into(),
                        artist: "Low Tide".into(),
                        cover: Some(std::sync::Arc::new(self.cover())),
                        playing: true,
                        position: 83.0,
                        length: 214.0,
                        at: Instant::now(),
                        next: true,
                        previous: true,
                        seek: true,
                    })));
                }
                Some(Check(n, f)) => {
                    let ok = f(s);
                    self.checks.push((n, ok));
                }
                Some(Round(_)) => {}
                Some(Dress(name)) => {
                    let file = |n: &str| self.papers.join(format!("{n}.png")).to_string_lossy().into_owned();
                    if let Some(p) = load(&file(name), 1920) {
                        s.message(Msg::Paper(file(name), dominant(&p.bgra)));
                        self.back = Some(p);
                    }
                    if s.papers.is_empty() {
                        s.papers_asked = true;
                        for n in ["dusk", "tide", "moss", "iris"] {
                            if let Some(p) = load(&file(n), 420) {
                                s.message(Msg::Choice(file(n), p));
                            }
                        }
                    }
                }
                Some(Film(n, f, cut)) => {
                    s.rest();
                    f(s);
                    for k in 0..18 {
                        self.still(s, &format!("{n}-{k:02}"), Some(cut));
                        s.restless();
                        s.advance(1.0 / 60.0);
                        let _ = s.draw();
                        let _ = s.g.end();
                    }
                }
                Some(Shot(n)) => self.shot(s, n),
                Some(Loupe(n, at)) => self.loupe(s, n, at),
                None => return,
            }
        }
    }
    /// A piece out of the middle of the wallpaper will do for a record.
    fn cover(&mut self) -> Picture {
        const SIDE: u32 = 300;
        let whole = load(&self.papers.join("iris.png").to_string_lossy(), SIDE * 16 / 9).unwrap_or_else(|| paper::render(SIDE * 16 / 9, SIDE));
        let (x, side) = ((whole.w - whole.h) / 2, whole.h);
        let row = |r: u32| ((r * whole.w + x) * 4) as usize..((r * whole.w + x + side) * 4) as usize;
        Picture { w: side, h: side, bgra: (0..side).flat_map(|r| whole.bgra[row(r)].to_vec()).collect() }
    }
    pub fn frame(&mut self, since: Option<Duration>, work: [f32; 4]) {
        self.frames.push((self.part, since, work));
    }
    /// The loupe as it would hang beside a pointer there, drawn the way it is drawn in earnest and laid over the picture of the shell.
    fn loupe(&mut self, s: &mut Shell, name: &str, at: (f32, f32)) {
        self.shot(s, name);
        let file = self.dir.join(format!("{name}.png")).to_string_lossy().into_owned();
        let Some(mut screen) = load(&file, 1 << 14) else { return };
        let (x, y) = ((at.0 * screen.w as f32) as i32, (at.1 * screen.h as f32) as i32);
        let mut cells: pick::Cells = [0; pick::CELLS * pick::CELLS * 4];
        let half = (pick::CELLS / 2) as i32;
        for (k, cell) in cells.chunks_exact_mut(4).enumerate() {
            let (cx, cy) = (x - half + (k % pick::CELLS) as i32, y - half + (k / pick::CELLS) as i32);
            if (0..screen.w as i32).contains(&cx) && (0..screen.h as i32).contains(&cy) {
                let from = ((cy as u32 * screen.w + cx as u32) * 4) as usize;
                cell.copy_from_slice(&screen.bgra[from..from + 4]);
            }
        }
        let Some(glass) = pick::picture(&cells, s.monitor.scale, &s.loupe_colours()) else { return };
        let (w, h) = (screen.w as i32, screen.h as i32);
        let (left, top) = pick::place((x, y), (0, 0, w, h), (glass.w as i32, glass.h as i32), (24.0 * s.monitor.scale) as i32);
        for gy in 0..glass.h as i32 {
            for gx in 0..glass.w as i32 {
                let (tx, ty) = (left + gx, top + gy);
                if !(0..w).contains(&tx) || !(0..h).contains(&ty) {
                    continue;
                }
                let (from, to) = (((gy * glass.w as i32 + gx) * 4) as usize, ((ty * w + tx) * 4) as usize);
                let keep = 255 - glass.bgra[from + 3] as u32;
                for i in 0..3 {
                    screen.bgra[to + i] = (glass.bgra[from + i] as u32 + screen.bgra[to + i] as u32 * keep / 255).min(255) as u8;
                }
            }
        }
        let _ = save(&self.dir.join(format!("{name}.png")), &screen);
    }
    /// What the shell has drawn, on the wallpaper alone. No window of anybody is in it.
    fn shot(&mut self, s: &mut Shell, name: &str) {
        self.still(s, name, None);
    }
    fn still(&mut self, s: &mut Shell, name: &str, cut: Option<(u32, u32, u32, u32)>) {
        let Ok(top) = s.copy() else { return };
        let back = self.back.get_or_insert_with(|| paper::render(top.w, top.h));
        let mut out = back.clone();
        for (o, t) in out.bgra.as_chunks_mut::<4>().0.iter_mut().zip(top.bgra.as_chunks::<4>().0) {
            let keep = 255 - t[3] as u32;
            for i in 0..3 {
                o[i] = (t[i] as u32 + o[i] as u32 * keep / 255).min(255) as u8;
            }
            o[3] = 255;
        }
        // The taskbar of Windows may have a part of the screen.
        let cut = cut.or(Some((0, 0, top.w, top.h)));
        if let Some((x, y, w, h)) = cut {
            let (x, y) = (x.min(out.w), y.min(out.h));
            let (w, h) = (w.min(out.w - x), h.min(out.h - y));
            let row = |r: u32| ((r * out.w + x) * 4) as usize..((r * out.w + x + w) * 4) as usize;
            let bgra = (y..y + h).flat_map(|r| out.bgra[row(r)].to_vec()).collect();
            out = Picture { w, h, bgra };
        }
        let _ = save(&self.dir.join(format!("{name}.png")), &out);
        // Saving takes longer than a frame and must not look like a slow one.
        self.until = Instant::now();
        self.frames.push(("saving", None, [0.0; 4]));
        s.touch();
    }
    pub fn report(&self) {
        let mut out = String::new();
        for (n, ok) in &self.checks {
            out += &format!("{} {n}\n", if *ok { "pass" } else { "FAIL" });
        }
        let mut parts: Vec<&str> = self.frames.iter().map(|f| f.0).filter(|p| *p != "saving").collect();
        parts.dedup();
        parts.sort();
        parts.dedup();
        for p in parts {
            // The frame after a picture was saved says nothing.
            let of: Vec<_> = self.frames.windows(2).filter(|w| w[1].0 == p && w[0].0 != "saving").map(|w| w[1]).collect();
            let (mut gap, mut work): (Vec<f32>, Vec<f32>) =
                (of.iter().filter_map(|f| f.1).map(|d| d.as_secs_f32() * 1000.0).collect(), of.iter().map(|f| f.2.iter().sum::<f32>()).collect());
            let first = work.first().copied().unwrap_or(0.0);
            gap.sort_by(f32::total_cmp);
            work.sort_by(f32::total_cmp);
            let q = |v: &[f32], k: f32| if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f32 * k) as usize] };
            out += &format!(
                "{p:15} frames {:4}  between: middle {:5.2} p95 {:5.2} p99 {:5.2} worst {:6.2} ms   work: first {:5.2} middle {:4.2} p99 {:4.2} worst {:5.2} ms\n",
                of.len(),
                q(&gap, 0.5),
                q(&gap, 0.95),
                q(&gap, 0.99),
                q(&gap, 1.0),
                first,
                q(&work, 0.5),
                q(&work, 0.99),
                q(&work, 1.0)
            );
        }
        let mut slow: Vec<_> = self.frames.windows(2).enumerate().filter(|(_, w)| w[0].0 != "saving" && w[1].0 != "saving").map(|(i, w)| (i, w[1])).collect();
        slow.sort_by(|a, b| b.1 .2.iter().sum::<f32>().total_cmp(&a.1 .2.iter().sum::<f32>()));
        for (i, f) in slow.iter().take(14) {
            out += &format!("slow: frame {i:4} {:15} hear {:6.2} paint {:6.2} send {:6.2} show {:6.2}\n", f.0, f.2[0], f.2[1], f.2[2], f.2[3]);
        }
        let _ = std::fs::write(self.dir.join("frames.txt"), &out);
        println!("{out}");
    }
}
