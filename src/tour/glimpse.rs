//! The live picture in the switcher, on a real desktop: only windows whose names begin with "Live " are offered.
use super::Do::*;
use super::*;

fn only_ours(s: &mut Shell) {
    s.discreet = false;
    s.on_key(Key::Next);
    s.on_key(Key::Next);
    if let Some(w) = &mut s.whole.switch {
        w.all.retain(|w| w.title.starts_with("Live "));
        w.at = 0;
    }
}
fn choose(s: &mut Shell, k: usize) {
    if let Some(w) = &mut s.whole.switch {
        w.at = k.min(w.all.len().saturating_sub(1));
    }
    s.touch();
    s.settle();
}

pub fn steps() -> Vec<Do> {
    vec![
        Round("glimpse"),
        Wait(1500),
        Part("glimpse"),
        Now(only_ours),
        Check("both windows are there", |s| s.whole.switch.as_ref().is_some_and(|w| w.all.len() == 2)),
        Wait(1500),
        Now(|_| println!("LOOK 1")),
        Wait(900),
        Now(|s| choose(s, 1)),
        Wait(1200),
        Check("there is a stage for the live pictures", |s| s.whole.stage.is_some()),
        Now(|_| println!("LOOK 2")),
        Wait(900),
        Now(|s| s.on_key(Key::Cancel)),
        Wait(900),
        Check("and it is gone afterwards", |s| s.whole.stage.is_none()),
        Now(|s| s.discreet = true),
    ]
}
