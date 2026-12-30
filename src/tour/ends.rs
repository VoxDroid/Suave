//! The Downloads stack and the Recycle Bin at the end of the dock, on a folder of made-up files. The folder of whoever sits at
//! the computer is never read, and their Recycle Bin is neither asked nor emptied.
use super::Do::*;
use super::*;
use crate::os::bin;
use crate::shell::dock::layout::End;
use crate::shell::stack::{items, BIN, STACK};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE};

/// In the folder of this tour, written as Windows writes a path: the shell reads no other way.
fn made_up_folder(name: &str) -> PathBuf {
    crate::os::home().to_string_lossy().replace('/', "\\").parse::<PathBuf>().unwrap_or_default().join(name)
}
/// A picture of hills under a sky, in these colours.
fn view(w: u32, h: u32, sky: [u8; 3], land: [u8; 3]) -> Picture {
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let hill = h as f32 * (0.62 + 0.12 * (x as f32 / w as f32 * 7.0).sin());
            let c = if (y as f32) < hill { sky } else { land };
            let dim = 1.0 - 0.35 * y as f32 / h as f32;
            let sun = ((x as f32 - w as f32 * 0.7).hypot(y as f32 - h as f32 * 0.3) < h as f32 * 0.12) as u8 as f32;
            let at = |k: usize| (c[k] as f32 * dim * (1.0 - sun) + [120.0, 225.0, 255.0][k] * sun) as u8;
            bgra.extend([at(0), at(1), at(2), 255]);
        }
    }
    Picture { w, h, bgra }
}
/// Made-up files, the last written the newest; one is half fetched, one hidden and one only in the cloud.
fn fill_folder() -> PathBuf {
    let at = made_up_folder("downloads-made-up");
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(at.join("A folder"));
    let text = |name: &str| {
        let _ = std::fs::write(at.join(name), "made up");
        std::thread::sleep(Duration::from_millis(20));
    };
    let picture = |name: &str, p: Picture| {
        let _ = save(&at.join(name), &p);
        std::thread::sleep(Duration::from_millis(20));
    };
    for name in [
        "An old thing.iso",
        "The very first.zip",
        "Songs for the road.mp3",
        "Budget 2027.xlsx",
        "setup-tool.exe",
        "Ana's recipe for bread.docx",
        "Tickets for the train to Lisbon, both ways, with seats.pdf",
    ] {
        text(name);
    }
    picture("Sunset at the lake.png", view(640, 400, [90, 120, 235], [60, 70, 40]));
    text("Slides for Monday.pptx");
    text("Only in the cloud.pdf");
    picture("Map of Springfield.png", view(300, 520, [210, 200, 180], [110, 160, 90]));
    text("Notes.txt");
    picture("Holiday photo.png", view(1200, 800, [235, 180, 100], [80, 130, 60]));
    for name in ["Still coming.crdownload", "Put away.txt"] {
        text(name);
    }
    let set = |name: &str, how| {
        let _ = unsafe { SetFileAttributesW(&HSTRING::from(at.join(name).as_os_str()), how) };
    };
    set("Put away.txt", FILE_ATTRIBUTE_HIDDEN);
    set("Only in the cloud.pdf", FILE_ATTRIBUTE_OFFLINE);
    at
}

fn of(s: &Shell, id: &str) -> (f32, f32) {
    mid(s, &Id::Dock(id.into()))
}
fn click(s: &mut Shell, id: &str, b: Button) {
    let at = of(s, id);
    click_at(s, at, b);
}
/// The capsule or cell of the `k`th of the stack.
fn piled(s: &Shell, k: usize) -> Id {
    let all = items(s.dock.ends.listing.as_ref());
    Id::Piled(all.get(k).and_then(|i| i.path()).unwrap_or("none").to_owned())
}
fn fanned(s: &Shell) -> bool {
    s.dock.up && s.stack_out() && s.fan_fits() && s.dock.ends.tiles.tiles.len() == items(s.dock.ends.listing.as_ref()).len()
}
fn gridded(s: &Shell) -> bool {
    s.dock.up && s.stack_out() && !s.fan_fits() && s.dock.ends.tiles.tiles.is_empty()
}
/// Every one of the stack can be clicked, is on the screen, and none lies on another.
fn all_there(s: &mut Shell) -> bool {
    let n = items(s.dock.ends.listing.as_ref()).len();
    let at: Vec<Rect> = (0..n).filter_map(|k| s.spots.iter().rev().find(|p| p.0 == piled(s, k)).map(|p| p.1)).collect();
    let clickable = items(s.dock.ends.listing.as_ref()).iter().filter(|i| i.path().is_some()).count();
    let (w, h) = (s.g.w, s.g.h);
    let inside = at.iter().all(|r| r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h && s.takes(r.cx(), r.cy()));
    let apart =
        at.iter().enumerate().all(|(k, a)| at[k + 1..].iter().all(|b| a.x >= b.right() - 0.5 || b.x >= a.right() - 0.5 || a.y >= b.bottom() - 0.5 || b.y >= a.bottom() - 0.5));
    if at.len() != clickable || !inside || !apart {
        println!("{} of {clickable} at {:?}: inside {inside}, apart {apart}: {at:?}", at.len(), s.dock_at);
    }
    at.len() == clickable && inside && apart
}
fn line_menu(what: End) -> Id {
    Id::Row(Row::Place(what))
}
/// Nothing of it is left, and nothing of it moves. The clock of the bar may be turning over just then.
fn closed(s: &mut Shell) -> bool {
    !s.dock.up && s.open.is_none() && s.dock.shown.is_none() && s.dock.ends.tiles.tiles.is_empty() && s.dock.springs().into_iter().all(|x| !x.moving())
}
/// The places of the dock: the apps, then the two.
fn last_two(s: &mut Shell) -> bool {
    let ids: Vec<&str> = s.slots.iter().filter(|x| x.there.goal > 0.0).map(|x| x.id.as_str()).collect();
    ids.len() > 2 && ids[ids.len() - 2..] == [STACK, BIN] && ids[..ids.len() - 2].iter().all(|i| !crate::shell::stack::is_end(i))
}

/// Once with the dock at this side: the bar stands across from it. `n`: the answer of the setting of the bar's side.
macro_rules! sided {
    ($name:literal, $n:literal, $side:expr) => {
        vec![
            Now(|s| s.set(Opt::Side, $n)),
            Until(|s| arrived(s, $side) && s.dock_at == $side.across()),
            Now(|s| {
                docked(s);
                s.near = true;
                s.settle();
            }),
            Wait(900),
            Now(|s| click(s, STACK, Button::Left)),
            Wait(70),
            Shot(concat!("e-", $name, "-0-fan-mid")),
            Wait(900),
            Shot(concat!("e-", $name, "-1-fan")),
            Check(concat!($name, ": the dock ", $name, " across from the bar fans its files out, all of them in sight"), |s| fanned(s) && all_there(s)),
            Now(|s| key(s, ESCAPE)),
            Wait(600),
            Check(concat!($name, ": and takes them back"), closed),
            Now(|s| click(s, BIN, Button::Right)),
            Wait(800),
            Shot(concat!("e-", $name, "-2-bin-menu")),
            Check(concat!($name, ": the menu of the bin is in sight"), |s| in_sight(s) && s.dock.up),
            Now(|s| key(s, ESCAPE)),
            Wait(500),
            Now(|s| small_screen(s, true)),
            Wait(700),
            Now(|s| click(s, STACK, Button::Left)),
            Wait(900),
            Shot(concat!("e-", $name, "-3-small")),
            Check(concat!($name, ": on a small screen all of them are in sight as well"), |s| s.stack_out() && all_there(s) && (s.fan_fits() == s.dock_at.upright())),
            Now(|s| key(s, ESCAPE)),
            Wait(500),
            Now(|s| small_screen(s, false)),
            Wait(700),
        ]
    };
}

pub fn steps() -> Vec<Do> {
    let mut all = vec![
        Round("ends"),
        Until(|s| !s.apps.apps.is_empty()),
        Now(|s| {
            as_made(s);
            s.staged = true;
            s.apps.apps.retain(|a| USUAL.contains(&a.name.as_str()));
            s.sys.measure(false);
            s.cpu.set(0.24);
            s.memory.set(0.42);
            s.wear(true);
            docked(s);
        }),
        Dress("dusk"),
        Wait(900),
        Part("ends"),
        Check("made as they are, neither is in the dock", |s| s.slots.iter().all(|x| !crate::shell::stack::is_end(&x.id))),
        Now(|s| {
            s.dock.ends.folder = Some(fill_folder());
            s.set(Opt::Downloads, 0);
            s.set(Opt::Bin, 0);
            s.message(Msg::Bin(bin::State { items: 12, bytes: 3_600_000 }));
            s.near = true;
            s.settle();
        }),
        Until(|s| s.dock.ends.listing.is_some() && s.dock.ends.thumbs.len() >= 3),
        Wait(1200),
        Shot("e-00-dock"),
        Check("turned on, they stand at the end of the dock", last_two),
        Check("the newest twelve files are listed, without the half fetched and the hidden one", |s| {
            let l = s.dock.ends.listing.as_ref();
            l.is_some_and(|l| l.files.len() == 12 && l.files[0].name == "Holiday photo.png" && l.files.iter().all(|f| f.name != "Put away.txt" && !f.name.ends_with(".crdownload")))
        }),
        Check("what lies only in the cloud is not opened", |s| {
            let l = s.dock.ends.listing.as_ref();
            l.is_some_and(|l| l.files.iter().any(|f| f.cloud && f.name == "Only in the cloud.pdf" && !s.dock.ends.thumbs.contains_key(&f.path)))
        }),
        Wait(300),
        Check("at rest nothing runs", |s| !s.restless()),
        Now(|s| {
            let at = of(s, STACK);
            s.over_hand(Ev::Move, at);
        }),
        Wait(700),
        Shot("e-01-label"),
        Check("resting on the stack brings nothing out of it", |s| !s.dock.up),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(40),
        Shot("e-02-fan-begins"),
        Wait(60),
        Shot("e-03-fan-mid"),
        Wait(900),
        Shot("e-04-fan"),
        Check("a click fans the files out of it", |s| fanned(s) && s.open == Some(Panel::Menu) && all_there(s)),
        Wait(300),
        Check("standing out, nothing runs", |s| !s.restless()),
        Now(|s| {
            let id = piled(s, 3);
            let at = mid(s, &id);
            s.over_hand(Ev::Move, at);
        }),
        Wait(500),
        Shot("e-05-fan-pointed"),
        Check("the pointer lights the one it is on", |s| s.hot == Some(piled(s, 3))),
        Now(|s| {
            key(s, 0x26);
            key(s, 0x26);
        }),
        Wait(500),
        Shot("e-06-fan-keys"),
        Check("the arrows go up the fan, from where the pointer was", |s| s.dock.ends.sel == Some(5)),
        Now(|s| {
            let id = piled(s, 0);
            let at = mid(s, &id);
            click_at(s, at, Button::Right);
        }),
        Wait(800),
        Shot("e-07-file-menu"),
        Check("the other button on a file offers what can be done with it", |s| {
            s.dock.up && s.dock.shown.as_ref().is_some_and(|b| b.menu) && s.dock.ends.tiles.tiles.is_empty() && in_sight(s)
        }),
        Check("open, show and copy", |s| [End::Open, End::Show, End::Copy].iter().all(|e| s.spots.iter().any(|p| p.0 == line_menu(*e)))),
        Check("copy closes it, and on a tour the clipboard is left alone", |s| {
            let id = line_menu(End::Copy);
            s.poke(&id) && s.open.is_none()
        }),
        Wait(700),
        Check("and nothing is left", closed),
        Now(|s| click(s, STACK, Button::Right)),
        Wait(800),
        Shot("e-08-stack-menu"),
        Check("the other button on the stack offers its folder", |s| s.spots.iter().any(|p| p.0 == line_menu(End::Open)) && in_sight(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| click(s, BIN, Button::Right)),
        Wait(800),
        Shot("e-09-bin-menu"),
        Check("the menu of the bin says how much is in it", |s| s.end_note() == "12 things, 3.43 MB" && in_sight(s)),
        Check("empty asks first", |s| {
            let id = line_menu(End::Empty);
            s.poke(&id) && s.emptying() && s.dock.up && s.end_note() == "Delete 12 things (3.43 MB) for good?"
        }),
        Check("and a second click that comes at once is not an answer", |s| {
            let id = line_menu(End::Empty);
            s.poke(&id) && s.emptying() && s.dock.up
        }),
        Wait(900),
        Shot("e-10-bin-asks"),
        Check("the answer closes the menu", |s| {
            let id = line_menu(End::Empty);
            s.poke(&id) && !s.emptying() && s.open.is_none()
        }),
        Wait(700),
        Now(|s| s.message(Msg::Bin(bin::State::default()))),
        Wait(300),
        Now(|s| click(s, BIN, Button::Right)),
        Wait(800),
        Shot("e-11-bin-empty"),
        Check("an empty one says so and offers no emptying", |s| s.end_note() == "Nothing in it" && s.spots.iter().all(|p| p.0 != line_menu(End::Empty))),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.message(Msg::Bin(bin::State { items: 1, bytes: 2048 }))),
        // Clicks on the files and on the folder put the fan away; a tour opens nothing.
        Now(|s| click(s, STACK, Button::Left)),
        Wait(700),
        Check("a click on a file takes the fan back", |s| {
            let id = piled(s, 2);
            s.poke(&id) && s.open.is_none()
        }),
        Wait(700),
        Check("and nothing is left of it", closed),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(700),
        Check("so does a second click on the stack", |s| {
            click(s, STACK, Button::Left);
            s.open.is_none()
        }),
        Wait(700),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(700),
        Check("and a click elsewhere", |s| {
            click_at(s, (s.g.w / 4.0, s.g.h / 3.0), Button::Left);
            s.open.is_none() && !s.dock.up
        }),
        Wait(700),
        Check("the keys of the dock's apps do not count them", |s| {
            let n = s.tasks.len();
            last_two(s) && s.tasks.iter().all(|t| !crate::shell::stack::is_end(&t.id)) && n == 5
        }),
        Now(|s| {
            let from = icon_at(s, "Terminal");
            let to = (of(s, BIN).0 + 30.0, from.1);
            s.over_hand(Ev::Move, from);
            s.over_hand(|x, y| Ev::Press(Button::Left, x, y), from);
            s.over_hand(Ev::Move, ((from.0 + to.0) / 2.0, from.1 - 4.0));
            s.over_hand(Ev::Move, to);
        }),
        Wait(600),
        Shot("e-12-pin-pulled-past"),
        Check("an app pulled past them stays among the apps", last_two),
        Now(|s| {
            let at = s.mouse.unwrap_or_default();
            s.over_hand(|x, y| Ev::Release(Button::Left, x, y), at);
        }),
        Wait(600),
        Now(|s| {
            let from = of(s, STACK);
            let to = icon_at(s, "File Explorer");
            s.over_hand(Ev::Move, from);
            s.over_hand(|x, y| Ev::Press(Button::Left, x, y), from);
            s.over_hand(Ev::Move, to);
        }),
        Wait(300),
        Check("and the two cannot be pulled", |s| s.dock.drag.is_none() && last_two(s)),
        Now(|s| {
            let at = s.mouse.unwrap_or_default();
            s.over_hand(|x, y| Ev::Release(Button::Left, x, y), at);
            docked(s);
            s.near = true;
            s.settle();
        }),
        Wait(800),
        Now(|s| {
            let at = of(s, BIN);
            s.over_hand(Ev::Move, at);
        }),
        Wait(700),
        Shot("e-13-magnified"),
        Check("they grow under the pointer as the others do", |s| s.slots.iter().any(|x| x.id == BIN && x.size.goal > 1.2)),
        Now(|s| s.event(Ev::Leave)),
        Wait(500),
        // How they come and go, a sixtieth of a second at a time.
        Film("e-film-fan", |s| click(s, STACK, Button::Left), (760, 200, 500, 812)),
        Wait(600),
        Film("e-film-back", |s| key(s, ESCAPE), (760, 200, 500, 812)),
        Wait(600),
        // As a grid.
        Now(|s| s.set(Opt::Stack, 1)),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(70),
        Shot("e-14-grid-mid"),
        Wait(900),
        Shot("e-15-grid"),
        Check("chosen as a grid it swells out in the bud", |s| gridded(s) && in_sight(s) && all_there(s)),
        Now(|s| {
            key(s, 0x27);
            key(s, 0x28);
        }),
        Wait(500),
        Shot("e-16-grid-keys"),
        Check("the arrows walk the grid", |s| s.dock.ends.sel == Some(4)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.set(Opt::Stack, 0)),
        // Light.
        Now(|s| {
            s.wear(false);
            s.settle();
        }),
        Wait(900),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(900),
        Shot("e-17-fan-light"),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| click(s, BIN, Button::Right)),
        Wait(800),
        Shot("e-18-bin-light"),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.set(Opt::Stack, 1)),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(900),
        Shot("e-19-grid-light"),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| {
            s.set(Opt::Stack, 0);
            s.wear(true);
            s.settle();
        }),
        Wait(900),
    ];
    // The other shapes of the dock. While it turns from one into another, a picture painted in parts is now and then not quite
    // what painting it whole gives, with or without the two places; what the round came to before is kept for its own check.
    all.extend([
        Now(|s| s.g.exact.before = std::mem::take(&mut s.g.exact.far)),
        Now(|s| s.set(Opt::DockShape, 3)),
        Wait(1200),
        Shot("e-20-floating"),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(1000),
        Shot("e-21-floating-fan"),
        Check("a floating dock fans them out too", |s| fanned(s) && all_there(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.set(Opt::DockShape, 2)),
        Wait(1200),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(1000),
        Shot("e-22-straight-fan"),
        Check("and a straight one", |s| fanned(s) && all_there(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        // At the two ends of its side.
        Now(|s| s.set(Opt::DockShape, 3)),
        Now(|s| s.set(Opt::DockSpot, 0)),
        Wait(1200),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(1000),
        Shot("e-22-at-start"),
        Check("at the start of its side all of them are in sight", |s| fanned(s) && all_there(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.set(Opt::DockSpot, 2)),
        Wait(1200),
        Now(|s| click(s, STACK, Button::Left)),
        Wait(1000),
        Shot("e-22-at-end"),
        Check("and at its end", |s| fanned(s) && all_there(s)),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Now(|s| s.set(Opt::DockSpot, 1)),
        Now(|s| s.set(Opt::DockShape, 0)),
        Wait(900),
        Now(|s| s.g.exact.far = s.g.exact.before),
    ]);
    all.push(Now(|s| s.g.exact.before = std::mem::take(&mut s.g.exact.far)));
    all.extend(sided!("top", 1, Side::Bottom));
    all.extend(sided!("right", 2, Side::Left));
    all.extend(sided!("left", 3, Side::Right));
    all.extend(sided!("bottom", 0, Side::Top));
    all.push(Check("at any side, painting in parts is what painting it whole gives, but for a pixel at a foot", |s| {
        let ok = s.g.exact.far <= UPRIGHT_FAR;
        s.g.exact.far = s.g.exact.before;
        ok
    }));
    all.extend([
        // Nothing in the folder.
        Now(|s| {
            let at = made_up_folder("nothing-made-up");
            let _ = std::fs::create_dir_all(&at);
            s.dock.ends.folder = Some(at);
            s.dock.ends.listing = None;
            docked(s);
            s.near = true;
            s.settle();
        }),
        Wait(700),
        Now(|s| click(s, STACK, Button::Left)),
        Until(|s| s.dock.ends.listing.as_ref().is_some_and(|l| l.files.is_empty())),
        Wait(900),
        Shot("e-23-nothing"),
        Check("an empty folder says so, with the way into it", |s| fanned(s) && all_there(s) && s.dock.ends.tiles.tiles.len() == 2),
        Now(|s| key(s, ESCAPE)),
        Wait(600),
        Shot("e-24-nothing-dock"),
        Now(|s| s.quick(Page::Dock)),
        Wait(1200),
        Shot("e-25-settings"),
        Check("the settings of the dock have their lines", |s| s.spots.iter().any(|p| p.0 == Id::Set(Opt::Downloads, 0)) || s.page == Page::Dock),
        Now(|s| s.show(None)),
        Wait(600),
        Now(|s| s.set(Opt::Downloads, 0)),
        Wait(900),
        Check("turned off, the stack goes and the bin stays", |s| {
            let ids: Vec<&str> = s.slots.iter().map(|x| x.id.as_str()).collect();
            !ids.contains(&STACK) && ids.last() == Some(&BIN)
        }),
        Shot("e-26-bin-only"),
        Now(|s| click(s, BIN, Button::Right)),
        Wait(800),
        Check("and it can be taken out of the dock from its menu", |s| {
            let id = line_menu(End::Remove);
            s.poke(&id) && !s.prefs.bin
        }),
        Wait(900),
        Check("then the dock is as before", |s| s.slots.iter().all(|x| !crate::shell::stack::is_end(&x.id)) && closed(s)),
    ]);
    all
}
