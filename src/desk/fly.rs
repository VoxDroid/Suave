//! A window on its way into the dock, or out of it: a live picture that shrinks into the icon of its program. Windows lets minimised windows
//! fly to where its own taskbar would have them, which nobody sees; so that is turned off for them, see `os/dress.rs`.
use super::*;

struct Bird {
    h: isize,
    root: IDCompositionVisual3,
    clip: IDCompositionRectangleClip,
    _picture: IDCompositionVisual2,
    _live: Live,
    from: [f32; 4],
    to: [f32; 4],
    round: f32,
    /// 0 at the window, 1 in the dock.
    t: Spring,
    out: bool,
}
pub struct Fly {
    area: RECT,
    birds: Vec<Bird>,
    /// Last, so that the pictures are gone before the window is.
    kit: Kit,
}
impl Fly {
    pub fn new(area: (i32, i32, i32, i32), scale: f32, gpu: &ID3D11Device) -> Result<Fly> {
        let (x, y, w, h) = area;
        Ok(Fly { area: RECT { left: x, top: y, right: x + w, bottom: y + h }, birds: vec![], kit: Kit::new(area, scale, gpu, false)? })
    }
    pub fn up(&self) -> bool {
        !self.birds.is_empty()
    }
    /// `at`: what was seen of the window, `all`: with its unseen edge, `icon`: where it goes to, all in pixels of the screen. `out`: the
    /// other way round, out of the dock. `below`: the window that stays in front, 0 for none.
    pub fn go(&mut self, h: isize, at: RECT, all: RECT, icon: RECT, out: bool, round: f32, below: isize) -> Result<()> {
        // Turned round on its way.
        if let Some(b) = self.birds.iter_mut().find(|b| b.h == h) {
            b.out = out;
            b.t.go(!out as u8 as f32);
            return Ok(());
        }
        let k = &self.kit;
        let (w, t) = (all.right - all.left, all.bottom - all.top);
        let part = |r: &RECT| [r.left - self.area.left, r.top - self.area.top, r.right - r.left, r.bottom - r.top].map(|v| v as f32);
        unsafe {
            let (mut v, mut thumb) = (std::ptr::null_mut(), 0isize);
            (k.shared)(k.win, hwnd(h), 2, &shift::how(w, t), k.dev.as_raw(), &mut v, &mut thumb).ok()?;
            let live = Live(thumb);
            if v.is_null() {
                return Err(E_POINTER.into());
            }
            let picture: IDCompositionVisual2 = IUnknown::from_raw(v).cast()?;
            let (root, cut): (IDCompositionVisual3, _) = (k.dev.CreateVisual()?.cast()?, k.dev.CreateVisual()?);
            root.SetOpacityMode(DCOMPOSITION_OPACITY_MODE_LAYER)?;
            let (from, to) = (part(&at), part(&icon));
            let clip = k.rounded(from[2], from[3], round)?;
            cut.SetClip(&clip)?;
            picture.SetOffsetX2((all.left - at.left) as f32)?;
            picture.SetOffsetY2((all.top - at.top) as f32)?;
            cut.AddVisual(&picture, false, None)?;
            root.AddVisual(&cut, false, None)?;
            k.root.AddVisual(&root, false, None)?;
            let mut t = Spring::unit(out as u8 as f32, 13.0);
            t.go(!out as u8 as f32);
            self.birds.push(Bird { h, root, clip, _picture: picture, _live: live, from, to, round, t, out });
        }
        self.put()?;
        unsafe {
            let first = if below != 0 { hwnd(below) } else { HWND_TOPMOST };
            let _ = SetWindowPos(self.kit.win, Some(first), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
        }
        Ok(())
    }
    /// One picture. Says which have arrived.
    pub fn step(&mut self, dt: f32) -> Vec<(isize, bool)> {
        if self.birds.is_empty() {
            return vec![];
        }
        self.birds.iter_mut().for_each(|b| b.t.step(dt));
        let _ = self.put();
        let (there, on): (Vec<Bird>, Vec<Bird>) = std::mem::take(&mut self.birds).into_iter().partition(|b| !b.t.moving());
        self.birds = on;
        for b in &there {
            let _ = unsafe { self.kit.root.RemoveVisual(&b.root) };
        }
        if self.birds.is_empty() {
            let _ = unsafe { ShowWindow(self.kit.win, SW_HIDE) };
        }
        let _ = unsafe { self.kit.dev.Commit() };
        there.into_iter().map(|b| (b.h, b.out)).collect()
    }
    fn put(&self) -> Result<()> {
        for b in &self.birds {
            let t = b.t.x.clamp(0.0, 1.0);
            // It narrows sooner than it falls, as if it were drawn into the icon.
            let (size, way) = (1.0 - (1.0 - t).powf(1.6), t * t * (3.0 - 2.0 * t));
            let k = (b.to[2] / b.from[2]).max(b.to[3] / b.from[3]).min(1.0);
            let k = 1.0 + (k - 1.0) * size;
            let mid = |n: usize| {
                let (a, z) = (b.from[n] + b.from[n + 2] / 2.0, b.to[n] + b.to[n + 2] / 2.0);
                a + (z - a) * way
            };
            let (w, h) = (b.from[2] * k, b.from[3] * k);
            unsafe {
                b.root.cast::<IDCompositionVisual2>()?.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: mid(0) - w / 2.0, M32: mid(1) - h / 2.0 })?;
                round_off(&b.clip, b.from[2], b.from[3], b.round.max(26.0 * size / k.max(0.05) * 0.4))?;
                b.root.SetOpacity2(1.0 - ((t - 0.72) / 0.28).clamp(0.0, 1.0))?;
            }
        }
        unsafe { self.kit.dev.Commit() }
    }
}
