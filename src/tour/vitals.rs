//! What keeps the computer busy, made up: an everyday computer, a very small one and a very large one.
use super::Do::*;
use super::*;
use crate::os::vitals::{Card, Drive, Memory, Program, Vitals};
use crate::shell::vitals::Of;
use std::sync::Arc;

const GB: u64 = 1 << 30;
fn wave(k: usize, by: f32) -> f32 {
    let x = k as f32 * by;
    (0.35 + 0.25 * x.sin() + 0.2 * (x * 2.7 + 1.0).sin()).clamp(0.02, 0.98)
}
/// The k-th second of a computer with so many threads, cards and drives.
fn second(k: usize, threads: usize, cards: usize, drives: usize, top: usize) -> Arc<Vitals> {
    let card = |n: usize| Card { id: n as u64 + 1, name: "Graphics".into(), busy: wave(k + 9 * n, 0.21), used: 3 * GB, total: 8 * GB };
    let drive = |n: usize| Drive {
        letter: char::from(b'C' + n as u8),
        busy: wave(k + 7 * n, 0.5) * 0.5,
        read: if n == 0 { 4.2e6 } else { 0.0 },
        write: 0.0,
        free: (390 + 100 * n as u64) * GB,
        size: 1900 * GB,
    };
    let names = ["Browser", "Editor", "Music player", "Mail", "Suave", "File Explorer", "One more"];
    let program = |n: usize| Program { exe: format!(r"C:\made up\{}.exe", names[n]), name: names[n].into(), busy: 0.12 / (n + 1) as f32, memory: (1400 >> n) << 20 };
    Arc::new(Vitals {
        busy: wave(k, 0.3),
        cores: (0..threads).map(|n| wave(k * 3 + n * 5, 0.4)).collect(),
        mhz: if threads > 1 { 3912 } else { 0 },
        processes: 231,
        memory: Memory { used: 11 * GB + (k as u64) * (20 << 20), total: 32 * GB, promised: 18 * GB, most: 40 * GB },
        cards: (0..cards).map(card).collect(),
        drives: (0..drives).map(drive).collect(),
        down: f64::from(wave(k, 0.37)) * 9e6,
        up: f64::from(wave(k + 20, 0.23)) * 2e6,
        top: (0..top).map(program).collect(),
    })
}
fn minute(s: &mut Shell, threads: usize, cards: usize, drives: usize, top: usize) {
    (0..70).for_each(|k| s.vitals_told(second(k, threads, cards, drives, top)));
}
fn page(s: &Shell) -> bool {
    s.open == Some(Panel::Quick) && s.page == Page::Load
}

/// For the pictures of the project page.
pub fn show(s: &mut Shell) {
    s.show(None);
    s.quick(Page::Load);
    minute(s, 16, 1, 2, 6);
}

pub fn steps() -> Vec<Do> {
    vec![
        Round("vitals"),
        Until(|s| !s.apps.apps.is_empty()),
        Now(|s| {
            as_made(s);
            lit(s, true);
            s.prefs.meters = true;
            s.prefs.memory = true;
            s.settle();
        }),
        Dress("dusk"),
        Wait(1200),
        Part("vitals"),
        Check("the rings open the page", |s| s.poke(&Id::Load) && page(s)),
        Wait(900),
        Check("before anything is known it is as deep as it says", roomy),
        Shot("80-nothing-yet"),
        Now(|s| minute(s, 12, 1, 2, 6)),
        Wait(60),
        Shot("81-flows-in"),
        Wait(900),
        Check("with everything it is as deep as it says", roomy),
        Check("a minute is there", |s| s.vitals.line(Of::Busy).count() == 61 && s.vitals.line(Of::Drive('D')).count() == 61),
        Shot("82-resources"),
        Wait(1200),
        Until(|s| !s.busy() && !s.paced()),
        Check("between two looks nothing is painted", |s| !s.restless()),
        Now(|s| s.vitals_told(second(71, 12, 1, 2, 6))),
        Check("a look sets it moving", |s| s.vitals.flow.moving()),
        Wait(900),
        Now(|s| lit(s, false)),
        Wait(900),
        Shot("83-light"),
        Now(|s| lit(s, true)),
        Now(|s| minute(s, 1, 0, 0, 0)),
        Wait(900),
        Check("a small computer has a small page", roomy),
        Shot("84-small"),
        Now(|s| minute(s, 128, 2, 6, 6)),
        Wait(900),
        Check("a large one has a long page", roomy),
        Shot("85-large"),
        Check("the way back can be clicked", |s| s.poke(&Id::Back) && s.page == Page::Main),
        Now(|s| {
            let before = s.vitals.line(Of::Busy).count();
            s.vitals_told(second(1, 1, 0, 0, 0));
            assert_eq!(s.vitals.line(Of::Busy).count(), before, "nobody looks");
        }),
        Wait(700),
        Now(|s| s.show(None)),
        Wait(600),
        Check("the rings open it again, and the lines begin anew", |s| s.poke(&Id::Load) && page(s) && s.vitals.line(Of::Busy).count() == 0),
        Wait(600),
        Check("the rings close it as well", |s| s.poke(&Id::Load) && s.open.is_none()),
        Wait(500),
        Now(|s| s.sys.closely(true)),
        Check("and with the real computer", |s| s.poke(&Id::Load) && page(s)),
        Until(|s| s.vitals.line(Of::Busy).count() >= 4),
        Wait(400),
        Check("the processor, the memory and the programs are known", |s| {
            let v = &s.vitals.now;
            !v.cores.is_empty() && v.memory.used > 0 && !v.top.is_empty() && v.top.iter().all(|p| !p.name.is_empty())
        }),
        Check("it is as deep as it says", roomy),
        Check("while the screen is off nothing is measured, and after that it goes on", |s| {
            // On a tour the screen counts as seen whatever it does.
            s.discreet = false;
            s.event(Ev::Asleep(true));
            let off = !s.sys.looks_closely();
            s.event(Ev::Asleep(false));
            s.discreet = true;
            off && s.sys.looks_closely()
        }),
        Now(|s| s.show(None)),
        Wait(1500),
        Now(|s| s.vitals.begin()),
        Wait(2500),
        Check("nothing is measured when nobody looks", |s| s.vitals.line(Of::Busy).count() == 0 && !s.sys.looks_closely()),
        Now(|s| s.sys.closely(false)),
    ]
}
