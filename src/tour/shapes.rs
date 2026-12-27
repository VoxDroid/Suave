//! The bar and the dock in every shape: at rest, with music, every panel, half way, at other sides, in light and on glass, on a
//! small screen and beside a maximised window.
use super::*;
use crate::prefs::{BarShape, DockShape};
use crate::shell::style::Form;

/// Islands of this roundness and height.
fn ended(s: &mut Shell, round: f32, high: f32) {
    let was = s.prefs.clone();
    (s.prefs.bar_shape, s.prefs.round, s.prefs.bar_height) = (BarShape::Islands, round, high);
    s.apply(&was);
    s.settle();
}
/// Has everything come to stand in the shapes that are chosen?
fn formed(s: &Shell) -> bool {
    let (bar, form) = s.wanted_forms();
    s.style.bar == bar
        && s.style.dock == form
        && s.bar_at == s.wanted_sides().0
        && s.dock_at == s.wanted_sides().1
        && s.rise.x == 1.0
        && [&s.rise, &s.dock_d, &s.side, &s.pill_w, &s.quick_w, &s.quick_d].iter().all(|x| !x.moving())
        && s.style.springs().iter().all(|x| !x.moving())
}
/// What the dock offers can be clicked, and every icon stands on the screen.
fn icons_in_sight(s: &mut Shell) -> bool {
    let icons: Vec<Rect> = s.spots.iter().filter(|p| matches!(p.0, Id::Dock(_))).map(|p| p.1).collect();
    !icons.is_empty() && icons.iter().all(|r| r.x >= 0.0 && r.y >= 0.0 && r.right() <= s.g.w && r.bottom() <= s.g.h)
}
/// The words of the bar stand inside the pieces they belong to.
fn on_their_pieces(s: &mut Shell) -> bool {
    if s.style.bar != BarShape::Islands {
        return true;
    }
    let (bar, screen, all) = (s.bar_at, s.screen(), s.pieces_along());
    let out: Vec<_> = s
        .spots
        .iter()
        .filter(|p| matches!(p.0, Id::Status(_) | Id::Desk(_) | Id::NewDesk | Id::Load))
        .filter(|(_, r)| {
            let (along, _) = bar.of(screen, r.middle());
            !all.iter().any(|(a, b)| along >= *a - 1.0 && along <= *b + 1.0)
        })
        .collect();
    if !out.is_empty() {
        println!("beside their pieces {all:?}: {out:?}");
    }
    out.is_empty()
}
/// A maximised window of nobody's in front.
fn maximised(s: &mut Shell, on: bool) {
    s.wins.retain(|w| w.id != NOBODY + 30);
    if on {
        opened(s, 30, "Notepad", "A long list - Notepad");
        if let Some(w) = s.wins.iter_mut().find(|w| w.id == NOBODY + 30) {
            w.maximised = true;
        }
        s.before = NOBODY + 30;
    } else {
        s.before = 0;
    }
    s.relay();
    s.settle();
}
fn chosen(s: &mut Shell, change: fn(&mut Prefs)) {
    let was = s.prefs.clone();
    change(&mut s.prefs);
    s.apply(&was);
}
fn shut(s: &mut Shell) {
    s.show(None);
    s.event(Ev::Leave);
}

/// The most pixels of one picture that may be far off while the shapes are toured, as at the foot of an upright dock. A shade
/// is another matter: where a floating dock slides in across the frame's edge, a whole repaint takes a few rows along that edge
/// a shade another way than the parts painted before it.
const LEFT_BEHIND: u32 = 100;

/// Everything once in one shape. `$n`: the answer of the setting.
macro_rules! shaped {
    ($name:literal, $n:literal) => {
        vec![
            Part($name),
            Now(|s| s.set(Opt::Shape, $n)),
            Wait(90),
            Shot(concat!("s-", $name, "-00-on-the-way")),
            Wait(110),
            Shot(concat!("s-", $name, "-00-on-the-way-2")),
            Until(formed),
            Now(|s| s.event(Ev::Leave)),
            Wait(900),
            Shot(concat!("s-", $name, "-01-rest")),
            Check(concat!($name, ": the shape is there and all of it can be clicked"), |s| formed(s) && all_reachable(s) && icons_in_sight(s)),
            Check(concat!($name, ": the words stand on their pieces"), on_their_pieces),
            Music(true),
            Wait(1200),
            Shot(concat!("s-", $name, "-02-music")),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(70),
            Shot(concat!("s-", $name, "-03-home-mid")),
            Wait(800),
            Shot(concat!("s-", $name, "-04-home")),
            Check(concat!($name, ": home grows out of the bar with what is in it"), |s| contents_inside(s) && all_reachable(s)),
            Check(concat!($name, ": painted in parts it is the same"), parts_are_whole),
            Now(shut),
            Wait(600),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(70),
            Shot(concat!("s-", $name, "-05-quick-mid")),
            Wait(800),
            Shot(concat!("s-", $name, "-06-quick")),
            Check(concat!($name, ": quick settings hang at the far end"), |s| contents_inside(s) && all_reachable(s)),
            Now(|s| s.quick(Page::Look)),
            Wait(900),
            Shot(concat!("s-", $name, "-07-look")),
            Check(concat!($name, ": the page of the look fits"), |s| contents_inside(s) && all_reachable(s) && fits(s)),
            Now(|s| s.quick(Page::Dock)),
            Wait(900),
            Shot(concat!("s-", $name, "-08-dock-page")),
            Check(concat!($name, ": and the page of the dock"), |s| contents_inside(s) && all_reachable(s) && fits(s)),
            Now(shut),
            Wait(600),
            Now(|s| s.show(Some(Panel::Sheet))),
            Wait(900),
            Shot(concat!("s-", $name, "-09-sheet")),
            Check(concat!($name, ": the sheet fits"), |s| contents_inside(s) && all_reachable(s)),
            Now(|s| s.show(Some(Panel::Session))),
            Wait(800),
            Shot(concat!("s-", $name, "-10-session")),
            Now(shut),
            Wait(600),
            Now(next_song),
            Wait(700),
            Shot(concat!("s-", $name, "-11-song")),
            Wait(3200),
            Now(|s| {
                s.message(Msg::Toast(Event::New(note(7, "Lunch on Sunday?", "I can bring the bread, if you bring the rest."))));
            }),
            Wait(700),
            Shot(concat!("s-", $name, "-12-news")),
            Check(concat!($name, ": a notification takes clicks where it is"), all_reachable),
            Now(|s| {
                s.whole.now = None;
                s.settle();
            }),
            Wait(500),
            Music(false),
            Now(|s| s.louder()),
            Wait(400),
            Shot(concat!("s-", $name, "-13-volume")),
            Now(|s| s.on_key(Key::Next)),
            Wait(700),
            Shot(concat!("s-", $name, "-14-switcher")),
            Check(concat!($name, ": the switcher can be clicked"), all_reachable),
            Now(|s| s.on_key(Key::Cancel)),
            Wait(1600),
            Now(|s| rest_on(s, "File Explorer")),
            Until(|s| s.dock.up),
            Wait(120),
            Shot(concat!("s-", $name, "-15-previews-mid")),
            Wait(900),
            Shot(concat!("s-", $name, "-16-previews")),
            Check(concat!($name, ": the pictures grow out of the dock"), |s| out(s, "File Explorer", false) && all_reachable(s)),
            Check(concat!($name, ": and the pointer can go up into them"), |s| {
                let at = mid(s, &Id::Card(NOBODY + 2));
                s.over_hand(Ev::Move, at);
                s.hot == Some(Id::Card(NOBODY + 2))
            }),
            Now(|s| s.event(Ev::Leave)),
            Wait(900),
            Now(|s| {
                menu_of(s, "File Explorer");
                recent(s);
            }),
            Wait(900),
            Shot(concat!("s-", $name, "-17-menu")),
            Check(concat!($name, ": and the menu"), |s| out(s, "File Explorer", true) && all_reachable(s)),
            Now(|s| key(s, ESCAPE)),
            Wait(600),
            Now(|s| s.show(Some(Panel::Start))),
            Wait(70),
            Shot(concat!("s-", $name, "-18-search-mid")),
            Wait(800),
            Shot(concat!("s-", $name, "-19-search")),
            Check(concat!($name, ": the search grows out of the dock"), |s| contents_inside(s) && all_reachable(s)),
            Now(shut),
            Wait(700),
            Now(|s| many(s, 4)),
            Wait(1200),
            Shot(concat!("s-", $name, "-20-desktops")),
            Now(|s| key(s, ESCAPE)),
            Wait(700),
            Now(|s| maximised(s, true)),
            Wait(700),
            Shot(concat!("s-", $name, "-21-maximised")),
            Now(|s| maximised(s, false)),
            Now(|s| small_screen(s, true)),
            Wait(900),
            Shot(concat!("s-", $name, "-22-small")),
            Check(concat!($name, ": on a small screen all of it can be clicked"), |s| all_reachable(s) && on_their_pieces(s)),
            Music(true),
            Wait(900),
            Now(|s| s.show(Some(Panel::Home))),
            Wait(900),
            Shot(concat!("s-", $name, "-23-small-home")),
            Check(concat!($name, ": and home fits it"), |s| contents_inside(s) && all_reachable(s)),
            Now(|s| s.quick(Page::Dock)),
            Wait(900),
            Shot(concat!("s-", $name, "-24-small-settings")),
            Now(shut),
            Wait(500),
            Music(false),
            Now(|s| small_screen(s, false)),
            Wait(900),
            // Light, and on glass.
            Now(|s| lit(s, false)),
            Wait(900),
            Shot(concat!("s-", $name, "-25-light")),
            Now(|s| s.show(Some(Panel::Quick))),
            Wait(900),
            Shot(concat!("s-", $name, "-26-light-quick")),
            Now(shut),
            Wait(500),
            Now(|s| s.set(Opt::Material, 1)),
            Wait(900),
            Shot(concat!("s-", $name, "-27-glass-light")),
            Now(|s| lit(s, true)),
            Wait(900),
            Shot(concat!("s-", $name, "-28-glass-dark")),
            Now(|s| rest_on(s, "File Explorer")),
            Until(|s| s.dock.up),
            Wait(900),
            Shot(concat!("s-", $name, "-29-glass-previews")),
            Now(|s| s.event(Ev::Leave)),
            Wait(900),
            Now(|s| s.set(Opt::Material, 0)),
            Wait(2500),
            Check(concat!($name, ": at rest nothing runs"), |s| !s.restless()),
        ]
    };
}

/// A picture of the shell as it is, after what was chosen has come to stand.
macro_rules! with {
    ($name:literal, $change:expr) => {
        vec![Now(|s| chosen(s, $change)), Until(formed), Wait(900), Shot($name), Check($name, |s| formed(s) && all_reachable(s) && icons_in_sight(s) && on_their_pieces(s))]
    };
}

/// How each of these rounds begins. They are several, so that they can run side by side.
fn begun(round: &'static str) -> Vec<Do> {
    vec![
        Round(round),
        Until(|s| !s.apps.apps.is_empty()),
        Now(|s| {
            as_made(s);
            // What the rounds before came to is kept for their own check.
            s.g.exact.before = std::mem::take(&mut s.g.exact.far);
            s.g.exact.gross = 0;
            // The rings would move with whatever else this computer does.
            s.sys.measure(false);
            s.cpu.set(0.24);
            s.memory.set(0.42);
            s.staged = true;
            s.apps.apps.retain(|a| USUAL.contains(&a.name.as_str()));
            s.sys.measure(false);
            s.cpu.set(0.24);
            s.memory.set(0.42);
            s.wear(true);
            docked(s);
        }),
        Dress("dusk"),
        Wait(1200),
    ]
}
/// And how it ends: as it began, at rest, and with nothing left behind.
fn closed() -> Vec<Do> {
    vec![
        Now(|s| as_made(s)),
        Until(formed),
        Wait(2500),
        Check("and then nothing runs", |s| !s.restless()),
        Check("with the shapes, painting in parts leaves nothing behind", |s| {
            let e = &s.g.exact;
            println!("exact with the shapes: most pixels of one picture off by more than 3: {}, by more than 16: {}", e.far, e.gross);
            let ok = e.gross <= LEFT_BEHIND;
            s.g.exact.far = s.g.exact.before;
            ok
        }),
    ]
}

pub(super) fn shapes() -> Vec<Do> {
    let mut all = begun("shapes");
    all.extend(shaped!("straight", 1));
    all.extend(shaped!("floating", 2));
    all.extend(closed());
    all.extend(begun("islands"));
    all.extend(shaped!("islands", 3));
    all.extend(closed());
    all.extend(begun("mixed"));
    // From islands back to the frame, watched on the way: it flows in.
    all.extend(vec![
        Now(|s| s.set(Opt::Shape, 3)),
        Until(formed),
        Wait(900),
        Now(|s| s.set(Opt::Shape, 0)),
        Wait(90),
        Shot("s-back-0"),
        Wait(130),
        Shot("s-back-1"),
        Until(formed),
        Wait(900),
        Shot("s-back-2-frame"),
        // A frame and a straight bar flow into each other, with the settings open.
        Now(|s| s.quick(Page::Look)),
        Wait(900),
        Check("the shape can be chosen on the page of the look", |s| set(s, Opt::Shape, 1)),
        Wait(80),
        Shot("s-flow-0"),
        Until(formed),
        Wait(700),
        Check("and the page stays open while the frame flows away", |s| s.open == Some(Panel::Quick) && s.style.bar == BarShape::Straight && s.side.x == 0.0),
        Check("to floating it goes out and comes back with the page", |s| set(s, Opt::Shape, 2)),
        Wait(60),
        Check("the settings close on the way", |s| s.open.is_none()),
        Until(|s| formed(s) && s.open == Some(Panel::Quick)),
        Wait(900),
        Check("and open again on the same page", |s| s.page == Page::Look && s.style.bar == BarShape::Floating),
        Now(shut),
        Wait(600),
    ]);
    all.extend(with!("s-mix-straight-top-floating-left", |p| {
        p.bar_shape = BarShape::Straight;
        p.dock_side = crate::prefs::DockPlace::Left;
        p.dock_shape = DockShape::Floating;
    }));
    all.extend(vec![
        Now(|s| rest_on(s, "Terminal")),
        Until(|s| s.dock.up),
        Wait(900),
        Shot("s-mix-left-previews"),
        Now(|s| s.event(Ev::Leave)),
        Wait(900),
        Now(|s| s.show(Some(Panel::Start))),
        Wait(900),
        Shot("s-mix-left-search"),
        Check("the search grows out of a floating dock at the left", |s| contents_inside(s) && all_reachable(s)),
        Now(shut),
        Wait(700),
    ]);
    all.extend(with!("s-mix-frame-floating-dock", |p| {
        p.bar_shape = BarShape::Frame;
        p.dock_side = Default::default();
        p.dock_line = true;
    }));
    all.extend(with!("s-mix-clear-dock", |p| p.dock_body = 0.55));
    all.extend(vec![Now(|s| rest_on(s, "Notepad")), Until(|s| s.dock.up), Wait(900), Shot("s-mix-clear-previews"), Now(|s| s.event(Ev::Leave)), Wait(900)]);
    all.extend(with!("s-mix-no-body", |p| {
        p.dock_body = 0.0;
        p.dock_line = false;
    }));
    all.extend(vec![Now(|s| lit(s, false)), Wait(900), Shot("s-mix-no-body-light"), Now(|s| lit(s, true)), Wait(900)]);
    all.extend(with!("s-mix-long", |p| {
        p.dock_body = 1.0;
        p.dock_long = true;
    }));
    all.extend(with!("s-mix-long-start-square", |p| {
        p.dock_spot = crate::prefs::DockSpot::Start;
        p.dock_round = 0.0;
        p.dock_gap = 4.0;
    }));
    all.extend(with!("s-mix-end-pill-roomy", |p| {
        p.dock_long = false;
        p.dock_spot = crate::prefs::DockSpot::End;
        p.dock_round = 1.0;
        p.dock_gap = 18.0;
        p.dock_air = 18.0;
        p.dock_space = 18.0;
    }));
    all.extend(vec![
        Now(|s| s.show(Some(Panel::Start))),
        Wait(900),
        Shot("s-mix-end-search"),
        Check("the search of a dock at one end stays on the screen", |s| contents_inside(s) && all_reachable(s)),
        Now(shut),
        Wait(700),
        Now(|s| menu_of(s, "Paint")),
        Wait(900),
        Shot("s-mix-end-menu"),
        Check("and so does its menu", |s| all_reachable(s) && in_sight(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(700),
    ]);
    all.extend(with!("s-mix-attached-start-tight", |p| {
        p.dock_shape = DockShape::Attached;
        p.dock_spot = crate::prefs::DockSpot::Start;
        p.dock_air = 6.0;
        p.dock_space = 2.0;
        p.dock_round = 0.1;
        p.dock_gap = 10.0;
    }));
    all.extend(with!("s-mix-strip-in-frame", |p| {
        as_prefs(p);
        p.dock_shape = DockShape::Straight;
    }));
    all.extend(vec![
        Now(|s| s.show(Some(Panel::Start))),
        Wait(900),
        Shot("s-mix-strip-search"),
        Check("the search swells out of a strip", |s| contents_inside(s) && all_reachable(s)),
        Now(shut),
        Wait(700),
        Now(|s| rest_on(s, "File Explorer")),
        Until(|s| s.dock.up),
        Wait(900),
        Shot("s-mix-strip-previews"),
        Now(|s| s.event(Ev::Leave)),
        Wait(900),
        Now(|s| s.louder()),
        Wait(400),
        Shot("s-mix-strip-volume"),
        Wait(1600),
    ]);
    all.extend(with!("s-mix-strip-straight-right", |p| {
        p.bar_shape = BarShape::Straight;
        p.dock_side = crate::prefs::DockPlace::Right;
    }));
    all.extend(with!("s-mix-attached-under-floating", |p| {
        p.bar_shape = BarShape::Floating;
        p.dock_side = Default::default();
        p.dock_shape = DockShape::Attached;
    }));
    all.extend(with!("s-mix-floating-bottom", |p| {
        p.bar_side = crate::prefs::Place::Bottom;
        p.dock_shape = DockShape::Bar;
    }));
    all.extend(vec![Now(|s| s.show(Some(Panel::Home))), Wait(900), Shot("s-mix-floating-bottom-home"), Check("at the bottom too", |s| contents_inside(s)), Now(shut), Wait(600)]);
    all.extend(with!("s-mix-islands-left", |p| {
        p.bar_shape = BarShape::Islands;
        p.bar_side = crate::prefs::Place::Left;
    }));
    all.extend(vec![
        Now(|s| s.show(Some(Panel::Home))),
        Wait(900),
        Shot("s-mix-islands-left-home"),
        Check("an upright piece in the middle grows into home", |s| contents_inside(s) && all_reachable(s)),
        Now(|s| s.show(Some(Panel::Quick))),
        Wait(900),
        Shot("s-mix-islands-left-quick"),
        Check("and the lower one into quick settings", |s| contents_inside(s) && all_reachable(s)),
        Now(shut),
        Wait(600),
        Now(|s| s.louder()),
        Wait(400),
        Shot("s-mix-islands-left-volume"),
        Wait(1600),
    ]);
    all.extend(with!("s-mix-islands-right", |p| p.bar_side = crate::prefs::Place::Right));
    all.extend(with!("s-mix-liquid-floating", |p| {
        p.bar_side = Default::default();
        p.bar_shape = BarShape::Floating;
        p.music = crate::prefs::Music::Liquid;
    }));
    all.extend(vec![Music(true), Wait(1200), Shot("s-mix-liquid-floating")]);
    all.extend(with!("s-mix-liquid-islands", |p| p.bar_shape = BarShape::Islands));
    all.extend(vec![Wait(600), Shot("s-mix-liquid-islands-2"), Music(false), Wait(900)]);
    all.extend(closed());
    all.extend(begun("ends"));
    // A page of the settings needs the room of the middle island. Its music goes with it, and stays away while nothing else moves.
    for (look, shot) in [((|s| s.set(Opt::Music, 3)) as fn(&mut Shell), "s-away-silk"), (|s| s.set(Opt::Music, 1), "s-away-bars")] {
        all.extend(vec![
            Now(|s| ended(s, 1.25, 39.0)),
            // As in earnest: Windows moves the music.
            Now(|s| s.humming_only = true),
            Now(look),
            Until(formed),
            Music(true),
            Wait(1500),
            Check("the music stands on its island", |s| !s.music_is_away()),
            Now(|s| s.quick(Page::Look)),
            Wait(2500),
            Shot(shot),
            Check("and goes with it when that makes way for the settings", Shell::music_is_away),
            Now(|s| s.show(None)),
            Wait(1500),
            Check("and comes back with it", |s| !s.music_is_away()),
            Music(false),
            Wait(900),
            Now(|s| {
                s.humming_only = false;
                s.touch();
            }),
            Wait(300),
        ]);
    }
    // However round all is and however high the bar: the button of an open panel stays inside its island, with air all around it.
    let ends: [(fn(&mut Shell), &'static str); 4] =
        [(|s| ended(s, 1.25, 39.0), "s-end-1"), (|s| ended(s, 1.5, 56.0), "s-end-2"), (|s| ended(s, 0.6, 44.0), "s-end-3"), (|s| ended(s, 1.5, 36.0), "s-end-4")];
    for (set, shot) in ends {
        all.extend(vec![
            Now(set),
            Until(formed),
            Wait(500),
            Now(|s| s.quick(Page::Main)),
            Wait(900),
            Shot(shot),
            Check("the button at the end of an island has the same air on every side", |s| {
                let high = s.button_size();
                let air = (s.prefs.bar_height - high) / 2.0;
                let round = crate::shell::style::near_round(s.prefs.bar_height, s.prefs.round) * s.prefs.round;
                // From the middle of the corner's round to that of the button, and the button's own.
                let off = (round - air - high / 2.0).max(0.0);
                // A corner sharper than the button's own round leaves it more room, not less.
                off == 0.0 && round <= air + high / 2.0 || round - (off.hypot(off) + high / 2.0) >= 5.0
            }),
            Now(|s| s.show(None)),
            Wait(500),
        ]);
    }
    // The presets that bring a shape.
    all.extend(vec![
        Now(|s| {
            as_made(s);
            s.preset(4);
        }),
        Until(formed),
        Wait(900),
        Shot("s-preset-line"),
        Now(|s| s.preset(5)),
        Until(formed),
        Wait(900),
        Shot("s-preset-isles"),
        Now(|s| s.preset(0)),
        Until(formed),
        Wait(900),
        Check("the plain preset goes back to the frame", |s| s.style.bar == BarShape::Frame && s.style.dock == Form::Attached),
    ]);
    all.extend(closed());
    all
}
fn as_prefs(p: &mut Prefs) {
    *p = Prefs::default();
}
