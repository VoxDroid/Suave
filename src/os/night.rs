//! The night light of Windows: whether it is on, and how warm it makes the screen. Windows has no call for it. It keeps both as small
//! records in the registry and follows them when they change, as when another computer of the same person has changed them. A record is taken
//! apart field by field, everything in it that is not ours stays as it is, and one that looks different from what is known here is never written.
use super::reg::{self, Root};
use super::Post;
use std::sync::{Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Night {
    pub on: bool,
    /// 0 to 1, as the slider in the settings of Windows.
    pub warmth: f32,
}

const PLACE: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current";
const STATE: &str = "windows.data.bluelightreduction.bluelightreductionstate";
const SETTINGS: &str = "windows.data.bluelightreduction.settings";
/// Newer versions of Windows keep a second record that does not leave the computer.
const HERE: &str = "perdevice";
/// The fields: there when it is on, and the colour in kelvin.
const ON: (u16, u8) = (0, INT32);
const KELVIN: (u16, u8) = (40, INT16);
/// The coldest and the warmest that Windows offers, and what it takes if nobody has chosen.
const COLD: f32 = 6500.0;
const WARM: f32 = 1200.0;
const USUAL: f32 = 0.48;

// The kinds of values in such a record ("Compact Binary" of Bond, version 1).
const STOP: u8 = 0;
const STOP_BASE: u8 = 1;
const STRUCT: u8 = 10;
const INT16: u8 = 15;
const INT32: u8 = 16;
const MAGIC: [u8; 4] = [0x43, 0x42, 1, 0];
/// What stands in front of the time and of the record inside, and what follows it.
const FRONT: [u8; 6] = [0x0a, 2, 1, 0, 0x2a, 6];
const INNER: [u8; 3] = [0x2a, 0x2b, 0x0e];
const END: [u8; 3] = [0, 0, 0];

fn varint(b: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (k, x) in b.iter().take(10).enumerate() {
        // The tenth has room for one bit.
        if k == 9 && x & 0x7e != 0 {
            return None;
        }
        v |= u64::from(x & 0x7f) << (7 * k);
        if x & 0x80 == 0 {
            return Some((v, k + 1));
        }
    }
    None
}
fn put(mut v: u64, to: &mut Vec<u8>) {
    while v >= 0x80 {
        to.push(v as u8 | 0x80);
        v >>= 7;
    }
    to.push(v as u8);
}
/// Its number, its kind, and how long it says so.
fn header(b: &[u8]) -> Option<((u16, u8), usize)> {
    let first = *b.first()?;
    let kind = first & 0x1f;
    Some(match first >> 5 {
        6 => ((u16::from(*b.get(1)?), kind), 2),
        7 => ((u16::from_le_bytes([*b.get(1)?, *b.get(2)?]), kind), 3),
        id => ((u16::from(id), kind), 1),
    })
}
/// How long a value of this kind is. None: one that does not appear in these records.
fn long(kind: u8, b: &[u8], deep: u8) -> Option<usize> {
    let n = match kind {
        2 | 3 | 14 => 1,
        4 | 5 | 6 | INT16 | INT32 | 17 => varint(b)?.1,
        7 => 4,
        8 => 8,
        STRUCT if deep < 8 => {
            let mut at = 0;
            loop {
                let ((_, kind), n) = header(b.get(at..)?)?;
                at += n;
                match kind {
                    STOP => break at,
                    STOP_BASE => {}
                    _ => at += long(kind, b.get(at..)?, deep + 1)?,
                }
            }
        }
        _ => return None,
    };
    (n <= b.len()).then_some(n)
}

#[derive(Clone, Debug, PartialEq)]
struct Record {
    /// When it was written, in seconds since 1970. The newest counts.
    time: u64,
    fields: Vec<((u16, u8), Vec<u8>)>,
    /// How it ends, and what a longer record has after that.
    rest: Vec<u8>,
}
impl Record {
    fn read(b: &[u8]) -> Option<Record> {
        let b = b.strip_prefix(&MAGIC)?.strip_prefix(&FRONT)?;
        let (time, n) = varint(b)?;
        let b = b[n..].strip_prefix(&INNER)?;
        let (count, n) = varint(b)?;
        let b = b[n..].strip_suffix(&END)?;
        if count != b.len() as u64 {
            return None;
        }
        let b = b.strip_prefix(&MAGIC)?;
        let (mut at, mut fields) = (0, vec![]);
        loop {
            let (what, n) = header(b.get(at..)?)?;
            if what.1 == STOP || what.1 == STOP_BASE {
                return Some(Record { time, fields, rest: b[at..].to_vec() });
            }
            at += n;
            let n = long(what.1, b.get(at..)?, 0)?;
            fields.push((what, b[at..at + n].to_vec()));
            at += n;
        }
    }
    fn bytes(&self) -> Vec<u8> {
        let mut inside = MAGIC.to_vec();
        for ((id, kind), v) in &self.fields {
            match id {
                0..=5 => inside.push((*id as u8) << 5 | kind),
                6..=255 => inside.extend([0xc0 | kind, *id as u8]),
                _ => {
                    inside.push(0xe0 | kind);
                    inside.extend(id.to_le_bytes());
                }
            }
            inside.extend(v);
        }
        inside.extend(&self.rest);
        let mut all = [&MAGIC[..], &FRONT].concat();
        put(self.time, &mut all);
        all.extend(INNER);
        put(inside.len() as u64, &mut all);
        all.extend(inside);
        all.extend(END);
        all
    }
    fn get(&self, what: (u16, u8)) -> Option<&[u8]> {
        self.fields.iter().find(|f| f.0 == what).map(|f| &f.1[..])
    }
    /// They stand in the order of their numbers.
    fn set(&mut self, what: (u16, u8), v: Option<Vec<u8>>) {
        self.fields.retain(|f| f.0 != what);
        if let Some(v) = v {
            let at = self.fields.iter().position(|f| f.0 .0 > what.0).unwrap_or(self.fields.len());
            self.fields.insert(at, (what, v));
        }
    }
    fn on(&self) -> bool {
        self.get(ON).is_some()
    }
    fn turn(&mut self, on: bool) {
        self.set(ON, on.then(|| vec![0]));
    }
    fn warmth(&self) -> f32 {
        let kelvin = self.get(KELVIN).and_then(varint).map(|(v, _)| (v >> 1) as f32);
        kelvin.map_or(USUAL, |k| ((COLD - k) / (COLD - WARM)).clamp(0.0, 1.0))
    }
    fn warm(&mut self, warmth: f32) {
        let kelvin = (COLD - warmth.clamp(0.0, 1.0) * (COLD - WARM)).round() as u64;
        let mut v = vec![];
        // Whole numbers with a sign are written doubled.
        put(kelvin << 1, &mut v);
        self.set(KELVIN, Some(v));
    }
}

fn place(of: &str) -> String {
    format!(r"{PLACE}\default${of}\{of}")
}
/// Both records of this name, as far as they are there. None if one of them cannot be understood: then nothing is to be written.
fn records(name: &str) -> Option<Vec<(String, Record)>> {
    let both = [name.to_owned(), format!("{name}{HERE}")];
    let mut all = vec![];
    for at in both.iter().map(|n| place(n)) {
        let Some(b) = reg::bytes(Root::User, &at, "Data") else { continue };
        let r = Record::read(&b).filter(|r| r.bytes() == b)?;
        all.push((at, r));
    }
    (!all.is_empty()).then_some(all)
}
fn newest(all: &[(String, Record)]) -> Option<&Record> {
    all.iter().map(|r| &r.1).max_by_key(|r| r.time)
}
/// None where Windows keeps it in a way that is not known here, and while nobody has seen that Windows follows what is written: then the
/// click leads to its settings.
pub fn read() -> Option<Night> {
    if !cfg!(feature = "night") {
        return None;
    }
    let on = newest(&records(STATE)?)?.on();
    Some(Night { on, warmth: records(SETTINGS).and_then(|r| newest(&r).map(Record::warmth)).unwrap_or(USUAL) })
}
fn write(name: &str, change: impl Fn(&mut Record)) -> bool {
    let Some(mut all) = records(name) else { return false };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // One from a computer whose clock is ahead has to be outdone as well.
    let time = all.iter().map(|r| r.1.time.saturating_add(1)).max().unwrap_or(0).max(now);
    all.iter_mut().all(|(at, r)| {
        change(r);
        r.time = time;
        reg::set_bytes(at, "Data", &r.bytes()).is_ok()
    })
}
/// What is still to be done, and whether somebody is at it. A hand on the slider asks faster than Windows can follow: only the last word
/// of each counts.
#[derive(Default)]
struct Asked {
    on: Option<bool>,
    warmth: Option<f32>,
    busy: bool,
}
static ASKED: Mutex<Asked> = Mutex::new(Asked { on: None, warmth: None, busy: false });
/// Turn it on or off, choose the warmth, or only look. How it is then is posted.
pub fn ask(on: Option<bool>, warmth: Option<f32>, post: Post<Option<Night>>) {
    if !cfg!(feature = "night") {
        return post(None);
    }
    let asked = || ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let mut a = asked();
    (a.on, a.warmth) = (on.or(a.on), warmth.or(a.warmth));
    if std::mem::replace(&mut a.busy, true) {
        return;
    }
    drop(a);
    super::spawn("night", move || loop {
        let mut a = asked();
        let (on, warmth) = (a.on.take(), a.warmth.take());
        drop(a);
        if on.is_none() && warmth.is_none() {
            // Said before the next one may begin, or an old answer could come after a newer one.
            post(read());
            let mut a = asked();
            if a.on.is_none() && a.warmth.is_none() {
                a.busy = false;
                return;
            }
        }
        if let Some(on) = on {
            write(STATE, |r| r.turn(on));
        }
        if let Some(w) = warmth {
            write(SETTINGS, |r| r.warm(w));
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> {
        s.split(' ').map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }
    /// As Windows 11 has written them.
    const OFF: &str = "43 42 01 00 0a 02 01 00 2a 06 95 ad 89 d9 06 2a 2b 0e 13 43 42 01 00 d0 0a 02 c6 14 e1 a4 ce ed de a7 e3 ee 01 00 00 00 00";
    const OFF_HERE: &str = "43 42 01 00 0a 02 01 00 2a 06 b7 8c b3 d9 06 2a 2b 0e 14 43 42 01 00 d0 0a 02 c6 14 e1 a4 ce ed de a7 e3 ee 01 01 00 00 00 00";
    const PLAIN: &str = "43 42 01 00 0a 02 01 00 2a 06 f9 ba be cb 06 2a 2b 0e 15 43 42 01 00 ca 14 0e 15 00 ca 1e 0e 07 00 ca 32 00 ca 3c 00 00 00 00 00";
    #[test]
    fn a_record_of_windows_comes_out_as_it_went_in() {
        for s in [OFF, OFF_HERE, PLAIN] {
            let r = Record::read(&hex(s)).unwrap();
            assert_eq!(r.bytes(), hex(s));
            assert!(!r.on());
        }
        assert_eq!(Record::read(&hex(OFF)).unwrap().time, 1_797_412_501);
        assert_eq!(Record::read(&hex(PLAIN)).unwrap().fields.iter().map(|f| f.0 .0).collect::<Vec<_>>(), [20, 30, 50, 60]);
    }
    #[test]
    fn on_is_one_field_more() {
        for s in [OFF, OFF_HERE] {
            let was = Record::read(&hex(s)).unwrap();
            let mut r = was.clone();
            r.turn(true);
            let b = r.bytes();
            assert_eq!((b.len(), b[18], &b[23..25]), (hex(s).len() + 2, hex(s)[18] + 2, &[0x10, 0][..]), "as Windows itself writes it");
            let mut back = Record::read(&b).unwrap();
            assert!(back.on());
            back.turn(true);
            assert_eq!(back, r, "on stays on");
            back.turn(false);
            assert_eq!(back, was);
        }
    }
    #[test]
    fn the_warmth_goes_in_its_place_and_comes_back() {
        let mut r = Record::read(&hex(PLAIN)).unwrap();
        assert_eq!(r.warmth(), USUAL);
        for w in [0.0, 0.25, 0.5, 1.0] {
            r.warm(w);
            let back = Record::read(&r.bytes()).unwrap();
            assert!((back.warmth() - w).abs() < 0.001, "{w}");
            assert_eq!(back.fields.iter().map(|f| f.0 .0).collect::<Vec<_>>(), [20, 30, 40, 50, 60]);
        }
        r.warm(9.0);
        assert_eq!(r.warmth(), 1.0);
    }
    #[test]
    fn what_is_not_known_is_left_alone() {
        let good = hex(OFF);
        assert_eq!(Record::read(&[]), None);
        for n in 0..good.len() {
            assert_eq!(Record::read(&good[..n]), None, "cut off after {n}");
        }
        // Whatever stands there, nothing falls over, and what is read is written as it was or not at all.
        let mut seed = 7u32;
        for s in [OFF, OFF_HERE, PLAIN] {
            for _ in 0..20_000 {
                let mut b = hex(s);
                for _ in 0..=seed % 3 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let at = (seed >> 8) as usize % b.len();
                    b[at] = (seed >> 24) as u8;
                }
                if let Some(r) = Record::read(&b) {
                    let _ = (r.on(), r.warmth(), r.bytes());
                }
            }
        }
        // Structs within structs without end.
        let mut deep = hex(OFF)[..18].to_vec();
        let inside = [&MAGIC[..], &[0x0a; 90]].concat();
        deep.push(inside.len() as u8);
        deep.extend(&inside);
        deep.extend(END);
        assert_eq!(Record::read(&deep), None);
    }
    #[test]
    fn numbers_of_any_size_are_written_and_read() {
        for v in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            let mut b = vec![];
            put(v, &mut b);
            assert_eq!(varint(&b), Some((v, b.len())));
        }
        assert_eq!((varint(&[]), varint(&[0x80]), varint(&[0xff; 12])), (None, None, None));
        assert_eq!(varint(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 2]), None, "more than there is room for");
        for (id, long) in [(3u16, 1), (200, 2), (40_000, 3)] {
            let r = Record { time: 1, fields: vec![((id, INT32), vec![4])], rest: vec![0] };
            let b = r.bytes();
            assert_eq!(Record::read(&b), Some(r), "{id} takes {long}");
        }
    }
    #[test]
    #[ignore = "reads what this computer has"]
    fn this_windows_is_understood() {
        println!("{:?}", read());
        assert!(records(STATE).is_some() && records(SETTINGS).is_some());
    }
}
