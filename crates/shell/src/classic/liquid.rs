//! Visuals live behind the original popup. Coordinates are physical pixels,
//! including the shadow padding of the transparent host.
use super::*;
use windows::UI::Composition::CompositionRoundedRectangleGeometry;
use windows::UI::Color;
use windows_numerics::Vector2;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Finish {
    pub radius: i32,
    pub refraction: u8,
    pub border: u8,
}

impl Finish {
    pub fn decorate(self, gfx: &Gfx, glass: &Glass, size: (i32, i32), pad: f32, scale: f32) -> Result<()> {
        glass.edge_glow(self.border)?;
        if self.refraction == 0 {
            return Ok(());
        }
        let amount = self.refraction as f32 / 100.;
        let _ = glass.refract(8. * amount * scale);
        // Narrow bevel. The blue and amber highlights fade into the live
        // backdrop, even on systems with no support for channel separation.
        let c = &gfx.compositor;
        let (w, h) = (size.0 as f32, size.1 as f32);
        let brush = c.CreateLinearGradientBrush()?;
        brush.SetStartPoint(Vector2 { X: 0., Y: 0.15 })?;
        brush.SetEndPoint(Vector2 { X: 1., Y: 0.85 })?;
        for (offset, (r, g, b)) in [
            (0., (29, 140, 211)), (0.27, (20, 50, 112)), (0.48, (93, 183, 212)),
            (0.67, (246, 149, 74)), (0.86, (111, 69, 151)), (1., (255, 190, 111)),
        ] {
            let color = Color { A: 255, R: r, G: g, B: b };
            brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(offset, color)?)?;
        }
        for (width, opacity) in [(12., 0.12), (6., 0.24), (2., 0.52)] {
            let width = (width * scale).min((w.min(h) - 2. * pad) * 0.5);
            let inset = pad + width * 0.5;
            let r = (self.radius as f32 - width * 0.5).max(0.);
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetOffset(Vector2 { X: inset, Y: inset })?;
            geo.SetSize(Vector2 { X: w - inset * 2., Y: h - inset * 2. })?;
            geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
            let stroke = c.CreateSpriteShapeWithGeometry(&geo)?;
            stroke.SetStrokeBrush(&brush)?;
            stroke.SetStrokeThickness(width)?;
            let layer = c.CreateShapeVisual()?;
            layer.SetSize(Vector2 { X: w, Y: h })?;
            layer.SetOpacity(amount * opacity)?;
            layer.Shapes()?.Append(&stroke)?;
            glass.content.Children()?.InsertAtTop(&layer)?;
        }
        Ok(())
    }
}

pub(super) struct Hover {
    geo: CompositionRoundedRectangleGeometry,
    pad: f32,
    scale: f32,
}

impl Hover {
    pub fn new(gfx: &Gfx, glass: &Glass, size: (i32, i32), pad: f32, scale: f32, dark: bool) -> Result<(Self, windows::UI::Composition::ShapeVisual)> {
        let c = &gfx.compositor;
        let layer = c.CreateShapeVisual()?;
        layer.SetSize(Vector2 { X: size.0 as f32, Y: size.1 as f32 })?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        let fill = if dark { Color { A: 162, R: 206, G: 226, B: 249 } } else { Color { A: 130, R: 49, G: 114, B: 191 } };
        shape.SetFillBrush(&c.CreateColorBrushWithColor(fill)?)?;
        layer.Shapes()?.Append(&shape)?;
        glass.content.Children()?.InsertAtTop(&layer)?;
        Ok((Self { geo, pad, scale }, layer))
    }

    fn position(&self, bounds: RECT, row: Option<RECT>) -> Result<()> {
        let Some(row) = row else { return self.geo.SetSize(Vector2::default()) };
        let w = (row.right - row.left) as f32 - 8. * self.scale;
        let h = (row.bottom - row.top) as f32 - 2. * self.scale;
        if w <= 0. || h <= 0. {
            return self.geo.SetSize(Vector2::default());
        }
        let r = h.min(w) * 0.5;
        self.geo.SetOffset(Vector2 {
            X: (row.left - bounds.left) as f32 + self.pad + 4. * self.scale,
            Y: (row.top - bounds.top) as f32 + self.pad + self.scale,
        })?;
        self.geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
        self.geo.SetSize(Vector2 { X: w, Y: h })
    }

    // Runs on the existing popup worker. Never query another app's menu
    // from the shell thread. No wakeups once the menu is dismissed.
    pub fn follow(self, h: HWND, thread: u32, bounds: RECT, rx: &Receiver<()>) {
        use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
        unsafe {
            if RoInitialize(RO_INIT_MULTITHREADED).is_err() {
                let _ = rx.recv();
                return;
            }
            let mut info = MENUBARINFO { cbSize: size_of::<MENUBARINFO>() as u32, ..Default::default() };
            if GetMenuBarInfo(h, OBJID_CLIENT, 0, &mut info).is_ok() && !info.hMenu.is_invalid() {
                let mut last = None;
                let mut index = None;
                while active(h, thread, bounds) {
                    let selected = |i: u32| {
                        let state = GetMenuState(info.hMenu, i, MF_BYPOSITION);
                        state != u32::MAX && state & MF_HILITE.0 != 0
                    };
                    index = index.filter(|i| selected(*i)).or_else(|| {
                        let count = GetMenuItemCount(Some(info.hMenu)).clamp(0, 512) as u32;
                        (0..count).find(|&i| selected(i))
                    });
                    let row = index.and_then(|i| {
                        let mut rect = RECT::default();
                        GetMenuItemRect(Some(h), info.hMenu, i, &mut rect).ok().map(|_| rect)
                    });
                    if row != last {
                        let _ = self.position(bounds, row);
                        last = row;
                    }
                    if rx.recv_timeout(Duration::from_millis(20)) != Err(RecvTimeoutError::Timeout) {
                        break;
                    }
                }
            } else {
                let _ = rx.recv();
            }
            drop(self);
            RoUninitialize();
        }
    }
}
