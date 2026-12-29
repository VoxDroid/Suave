//! The music as something of its own above the picture. A still picture of the look, the sheet, is painted once and handed over; after
//! that Windows is only told how the pieces of it are cut, moved and stretched, a few numbers for each. Nothing is painted while the
//! music plays, and the picture of the shell is not touched.
//!
//! It is a tree of DirectComposition above that of the picture, not part of it: a change that is sent this way costs about half.
//! Left and right of the pill the music is the same, so a piece and its mirror image share their cut, and it is said once.
use crate::base::music::{Form, Lie, Made, Map, Sprite, Strip, STILL};
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::{Matrix3x2, Matrix4x4};

/// One piece on one side, with how visible it was said to be.
struct Piece {
    body: IDCompositionVisual3,
    seen: Cell<f32>,
}
/// All the pieces of one side of the pill, turned and mirrored as that side lies.
struct Side {
    body: IDCompositionVisual2,
    room: IDCompositionRectangleClip,
    /// Told last: how it lies, how much of the strip there is room for, and how thick that is.
    told: Cell<(Lie, usize, usize)>,
    pieces: Vec<Piece>,
}
/// How a piece is moved and stretched: flat, or seen at a slant.
enum Turn {
    Flat(IDCompositionMatrixTransform),
    Slant(IDCompositionMatrixTransform3D),
}
/// What a piece and its mirror image share, so that it is said once, with what was told last: the cut, the radius of its corners,
/// and the way the piece is turned.
struct Both {
    cut: IDCompositionRectangleClip,
    told: Cell<([f32; 4], f32)>,
    turn: Turn,
    turned: Cell<Map>,
}
pub struct Canvas {
    device: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    all: IDCompositionVisual2,
    card: ID3D11Device,
    hand: ID3D11DeviceContext,
    maker: IDXGIFactory2,
    /// The sheet, and what it was painted for.
    sheet: Option<(IDXGISwapChain1, Made)>,
    both: Vec<Both>,
    sides: Vec<Side>,
    /// Something has been said and not yet sent.
    unsent: bool,
}

impl Canvas {
    /// `like`: the swap chain of the picture, for its card.
    pub(super) fn new(window: HWND, like: &IDXGISwapChain1) -> Result<Canvas> {
        unsafe {
            let card: ID3D11Device = like.GetDevice()?;
            let maker: IDXGIFactory2 = like.GetParent()?;
            let hand = card.GetImmediateContext()?;
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice3(None::<&IUnknown>)?;
            let target = device.CreateTargetForHwnd(window, true)?;
            let all = device.CreateVisual()?;
            // Or the round ends would be cut in steps.
            all.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
            target.SetRoot(&all)?;
            Ok(Canvas { device, _target: target, all, card, hand, maker, sheet: None, both: vec![], sides: vec![], unsent: false })
        }
    }
    /// Have the sheet for this look, painted anew only when it is another one.
    pub fn sheet(&mut self, made: &Made) -> Result<()> {
        if self.sheet.as_ref().is_some_and(|s| s.1 == *made) {
            return Ok(());
        }
        let strip: Strip = made.sheet();
        if strip.px.is_empty() {
            return Ok(());
        }
        let size = |s: &IDXGISwapChain1| unsafe { s.GetDesc1() }.map_or((0, 0), |d| (d.Width as usize, d.Height as usize));
        // A look that changes starts afresh, or a piece would keep what only the last one says of it.
        if self.sheet.as_ref().is_some_and(|s| s.1.form != made.form) {
            self.clear();
        }
        unsafe {
            let swap = match self.sheet.as_ref().map(|s| s.0.clone()).filter(|s| size(s) == (strip.long, strip.deep)) {
                Some(swap) => swap,
                None => {
                    let desc = DXGI_SWAP_CHAIN_DESC1 {
                        Width: strip.long as u32,
                        Height: strip.deep as u32,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        BufferCount: 2,
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        ..Default::default()
                    };
                    let swap = self.maker.CreateSwapChainForComposition(&self.card, &desc, None)?;
                    for p in self.sides.iter().flat_map(|s| &s.pieces) {
                        p.body.SetContent(&swap)?;
                    }
                    self.unsent = true;
                    swap
                }
            };
            let at = swap.GetBuffer::<ID3D11Texture2D>(0)?;
            self.hand.UpdateSubresource(&at, 0, None, strip.px.as_ptr() as _, strip.long as u32 * 4, 0);
            swap.Present(0, DXGI_PRESENT(0)).ok()?;
            self.sheet = Some((swap, *made));
        }
        Ok(())
    }
    /// No pieces are left.
    fn clear(&mut self) {
        for s in &mut self.sides {
            // Should Windows refuse, it is gone with the device, and all of this with it in a moment.
            let _ = unsafe { s.body.RemoveAllVisuals() };
            s.pieces.clear();
        }
        self.both.clear();
        self.unsent = true;
    }
    /// So many pieces on each of the two sides.
    fn pieces(&mut self, n: usize) -> Result<()> {
        unsafe {
            while self.sides.len() < 2 {
                let body = self.device.CreateVisual()?;
                let room = self.device.CreateRectangleClip()?;
                body.SetClip(&room)?;
                self.all.AddVisual(&body, true, None)?;
                self.sides.push(Side { body, room, told: Cell::new(Default::default()), pieces: vec![] });
            }
            if self.both.len() > n {
                self.clear();
            }
            let Some((sheet, made)) = &self.sheet else { return Ok(()) };
            // Stretches of a line meet edge to edge, and two soft edges side by side would leave a seam. Their edges along the line
            // are soft in the sheet itself.
            let joined = matches!(made.form, Form::Silk | Form::Tide);
            while self.both.len() < n {
                let cut = self.device.CreateRectangleClip()?;
                let turn = if joined { Turn::Slant(self.device.CreateMatrixTransform3D()?) } else { Turn::Flat(self.device.CreateMatrixTransform()?) };
                let mut pair = vec![];
                for s in &self.sides {
                    let body: IDCompositionVisual3 = self.device.CreateVisual()?.cast()?;
                    body.SetContent(sheet)?;
                    body.SetClip(&cut)?;
                    body.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
                    if joined {
                        body.SetBorderMode(DCOMPOSITION_BORDER_MODE_HARD)?;
                    }
                    match &turn {
                        Turn::Flat(t) => IDCompositionVisual::SetTransform(&body, t)?,
                        // As a transform of its own and not as an effect: that one would be cut only after it is laid at a slant.
                        Turn::Slant(t) => IDCompositionVisual3::SetTransform(&body, t)?,
                    }
                    body.SetOpacity2(0.0)?;
                    s.body.AddVisual(&body, true, None)?;
                    pair.push(Piece { body, seen: Cell::new(0.0) });
                }
                // Both or neither: whoever goes through them counts on as many on each side.
                self.sides.iter_mut().zip(pair).for_each(|(s, p)| s.pieces.push(p));
                self.both.push(Both { cut, told: Cell::new(([f32::NAN; 4], 0.0)), turn, turned: Cell::new(STILL) });
                self.unsent = true;
            }
        }
        Ok(())
    }
    /// The pieces as they are now. `sides`: how each side lies, how much of the strip there is room for, and how thick it is;
    /// `veil`: how visible all of it is. Only what has changed is said.
    pub fn show(&mut self, pieces: &[Sprite], sides: [(Lie, usize, usize); 2], veil: f32) -> Result<()> {
        if self.sheet.is_none() {
            return Ok(());
        }
        self.pieces(pieces.len())?;
        for (k, s) in pieces.iter().enumerate().take(self.both.len()) {
            // What cannot be seen need not be told where it is.
            let seen = (s.seen * veil * 100.0).round().clamp(0.0, 100.0) / 100.0;
            // Where there is no room at all there is nothing to divide by.
            let seen = if seen.is_finite() { seen } else { 0.0 };
            if seen > 0.0 {
                let both = &self.both[k];
                let old = both.told.replace((s.cut, s.round));
                if old != (s.cut, s.round) {
                    let [l, t, r, b] = s.cut;
                    let cut = &both.cut;
                    unsafe {
                        if old.0[0] != l {
                            cut.SetLeft2(l)?;
                        }
                        if old.0[1] != t {
                            cut.SetTop2(t)?;
                        }
                        if old.0[2] != r {
                            cut.SetRight2(r)?;
                        }
                        if old.0[3] != b {
                            cut.SetBottom2(b)?;
                        }
                        if old.1 != s.round {
                            let r = s.round;
                            cut.SetTopLeftRadiusX2(r)?;
                            cut.SetTopLeftRadiusY2(r)?;
                            cut.SetTopRightRadiusX2(r)?;
                            cut.SetTopRightRadiusY2(r)?;
                            cut.SetBottomLeftRadiusX2(r)?;
                            cut.SetBottomLeftRadiusY2(r)?;
                            cut.SetBottomRightRadiusX2(r)?;
                            cut.SetBottomRightRadiusY2(r)?;
                        }
                    }
                    self.unsent = true;
                }
                if both.turned.replace(s.map) != s.map {
                    let m = s.map;
                    unsafe {
                        match &both.turn {
                            Turn::Flat(t) => t.SetMatrix(&Matrix3x2 { M11: m[0][0], M12: m[0][1], M21: m[1][0], M22: m[1][1], M31: m[2][0], M32: m[2][1] })?,
                            Turn::Slant(t) => {
                                let m = Matrix4x4 {
                                    M11: m[0][0],
                                    M12: m[0][1],
                                    M14: m[0][2],
                                    M21: m[1][0],
                                    M22: m[1][1],
                                    M24: m[1][2],
                                    M33: 1.0,
                                    M41: m[2][0],
                                    M42: m[2][1],
                                    M44: m[2][2],
                                    ..Default::default()
                                };
                                t.SetMatrix(&m)?;
                            }
                        }
                    }
                    self.unsent = true;
                }
            }
            for side in &self.sides {
                let p = &side.pieces[k];
                if p.seen.replace(seen) != seen {
                    unsafe { p.body.SetOpacity2(seen)? };
                    self.unsent = true;
                }
            }
        }
        for (side, new) in self.sides.iter().zip(sides) {
            let old = side.told.replace(new);
            let (lie, long, deep) = new;
            if old.0 != lie {
                let m = Matrix3x2 { M11: lie.along.0, M12: lie.along.1, M21: lie.across.0, M22: lie.across.1, M31: lie.at.0, M32: lie.at.1 };
                unsafe { IDCompositionVisual::SetTransform2(&side.body, &m)? };
                self.unsent = true;
            }
            if (old.1, old.2) != (long, deep) {
                unsafe {
                    side.room.SetLeft2(0.0)?;
                    side.room.SetTop2(0.0)?;
                    side.room.SetRight2(long as f32)?;
                    side.room.SetBottom2(deep as f32)?;
                }
                self.unsent = true;
            }
        }
        Ok(())
    }
    /// Nothing of it is seen any more.
    pub fn hide(&mut self) -> Result<()> {
        for p in self.sides.iter().flat_map(|s| &s.pieces) {
            if p.seen.replace(0.0) != 0.0 {
                unsafe { p.body.SetOpacity2(0.0)? };
                self.unsent = true;
            }
        }
        Ok(())
    }
    /// All that was said arrives in one piece. Nothing is sent, and nothing woken, when nothing was.
    pub fn send(&mut self) -> Result<()> {
        if std::mem::take(&mut self.unsent) {
            unsafe { self.device.Commit()? };
        }
        Ok(())
    }
    /// How many pieces are to be seen, how many there are, and which look they are of.
    #[cfg(feature = "tour")]
    pub fn seen(&self) -> (usize, usize, Option<Form>) {
        let all = || self.sides.iter().flat_map(|s| &s.pieces);
        (all().filter(|p| p.seen.get() > 0.0).count(), all().count(), self.sheet.as_ref().map(|s| s.1.form))
    }
}
