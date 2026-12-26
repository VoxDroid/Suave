//! What can be chosen, kept in one small file. Whatever is missing or wrong in it is as it was made.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A question with a few answers. The first word after the name is the answer nobody had to give.
macro_rules! choice {
    ($(#[$about:meta])* $question:ident, $usual:ident { $($answer:ident = $word:literal),+ }) => {
        $(#[$about])*
        #[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
        #[serde(rename_all = "kebab-case")]
        pub enum $question { $($answer),+ }
        impl $question {
            /// As they stand in the settings.
            pub const WORDS: &'static [&'static str] = &[$($word),+];
            pub const ALL: &'static [Self] = &[$(Self::$answer),+];
            pub fn at(self) -> usize {
                self as usize
            }
        }
        impl Default for $question {
            fn default() -> Self {
                Self::$usual
            }
        }
    };
}
choice!(Material, Solid { Solid = "Solid", Glass = "Glass" });
choice!(
    /// What the bar does while music plays.
    Music, Bars { Off = "Off", Bars = "Bars", Liquid = "Liquid" }
);
choice!(Pace, Quick { Calm = "Calm", Quick = "Quick", Instant = "Instant" });
choice!(
    /// When the dock is there: while nothing covers it, all the time, or only when the pointer asks for it.
    Dock, Free { Touch = "On touch", Free = "When free", Always = "Always" }
);
choice!(Size, Medium { Small = "Small", Medium = "Medium", Large = "Large" });
choice!(Clock, System { System = "Windows", H12 = "12 h", H24 = "24 h" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Prefs {
    pub material: Material,
    /// The hue of everything, in degrees. None: from the wallpaper.
    pub hue: Option<u16>,
    pub music: Music,
    pub pace: Pace,
    /// How wide the frame is beside and below the windows.
    pub frame: f32,
    pub dock: Dock,
    pub icons: Size,
    pub clock: Clock,
    pub date: bool,
    /// How busy the processor and the memory are, in the bar.
    pub meters: bool,
    /// Suave glides from desktop to desktop itself; Windows would take the bar along.
    pub glide: bool,
    /// Ask GitHub once a day for a newer version. Only for those who choose it: by itself Suave sends nothing.
    pub update_daily: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            material: Default::default(),
            hue: None,
            music: Default::default(),
            pace: Default::default(),
            frame: 10.0,
            dock: Default::default(),
            icons: Default::default(),
            clock: Default::default(),
            date: true,
            meters: true,
            glide: true,
            update_daily: false,
        }
    }
}

pub const MOST_FRAME: f32 = 20.0;

impl Prefs {
    /// Every line on its own, so that one mistake does not cost all the others.
    fn read(s: &str) -> Self {
        let mut p = Self::default();
        let Ok(all) = s.parse::<toml::Table>() else { return p };
        for (k, v) in all {
            let one = toml::Table::from_iter([(k, v)]);
            let mut whole = toml::Table::try_from(&p).unwrap_or_default();
            whole.extend(one);
            if let Ok(q) = whole.try_into() {
                p = q;
            }
        }
        p.frame = if p.frame.is_finite() { p.frame.clamp(0.0, MOST_FRAME) } else { 10.0 };
        p.hue = p.hue.map(|h| h % 360);
        p
    }
    fn file() -> PathBuf {
        crate::os::home().join("suave.toml")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::file()).map(|s| Self::read(&s)).unwrap_or_default()
    }
    /// The old file stays until the new one is complete.
    pub fn save(&self) {
        let (Ok(s), f) = (toml::to_string(self), Self::file()) else { return };
        let new = f.with_extension("new");
        if f.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&new, s).is_ok() {
            let _ = std::fs::rename(&new, &f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_back_as_it_was_written() {
        let p = Prefs { material: Material::Glass, hue: Some(200), music: Music::Off, frame: 4.0, date: false, dock: Dock::Touch, ..Default::default() };
        assert_eq!(Prefs::read(&toml::to_string(&p).unwrap()), p);
        assert_eq!(Prefs::read(""), Prefs::default());
        assert_eq!(Prefs::read("this is = = not toml"), Prefs::default());
    }
    #[test]
    fn one_mistake_does_not_cost_the_rest() {
        let p = Prefs::read("material = 'glass'\npace = 'backwards'\nframe = 900\nhue = 725\nunknown = 3\ndate = false");
        assert_eq!(p, Prefs { material: Material::Glass, frame: MOST_FRAME, hue: Some(5), date: false, ..Default::default() });
    }
}
