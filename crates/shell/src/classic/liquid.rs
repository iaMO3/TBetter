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
    pub dark: bool,
    pub opacity: u8,
    pub frosted: bool,
}

impl Finish {
    pub fn decorate(self, glass: &Glass, scale: f32) -> Result<()> {
        glass.edge_glow(self.border)?;
        if self.frosted {
            glass.frosted_material(self.refraction, scale, self.dark, 0.84, true)
        } else {
            glass.liquid(self.refraction, scale, self.dark, Some(self.opacity))
        }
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
        let fill = if dark { Color { A: 48, R: 206, G: 226, B: 249 } } else { Color { A: 42, R: 49, G: 114, B: 191 } };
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
        let r = (h.min(w) * 0.5).min(6. * self.scale);
        self.geo.SetOffset(Vector2 {
            X: (row.left - bounds.left) as f32 + self.pad + 4. * self.scale,
            Y: (row.top - bounds.top) as f32 + self.pad + self.scale,
        })?;
        self.geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
        self.geo.SetSize(Vector2 { X: w, Y: h })
    }

    // Runs on the existing popup worker. Never query another app's menu
    // from the shell thread. No wakeups once the menu is dismissed.
    pub fn follow(self, h: HWND, thread: u32, bounds: RECT, rx: &Receiver<()>, mut source: Option<&mut ink::Source>) {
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
                    if let Some(ink) = source.as_mut() { ink.refresh(h, thread, bounds); }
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
