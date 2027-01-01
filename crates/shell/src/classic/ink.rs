//! Recover the native foreground from a layered Win32 popup. Only standard,
//! uniform menu backgrounds qualify. Never read a screen DC or send a paint
//! request to another app. The source is the popup's own redirected bitmap.
use super::*;
use std::sync::mpsc::{sync_channel, SyncSender};
use tbetter_compose::{Bitmap, Layer};
use windows_numerics::Vector3;

pub(super) struct Frame {
    pixels: Vec<u8>,
    ready: SyncSender<()>,
    dark: bool,
}

pub(super) struct Source {
    link: crate::jobs::Link,
    tx: Sender<Frame>,
    opacity: u8,
    previous: Option<u64>,
    checked: std::time::Instant,
}

pub(super) fn pair(link: &crate::jobs::Link, opacity: u8) -> (Source, Receiver<Frame>) {
    let (tx, rx) = channel();
    (Source { link: link.clone(), tx, opacity, previous: None, checked: std::time::Instant::now() }, rx)
}

impl Frame {
    pub(super) fn clear(&self) -> bool {
        self.pixels.is_empty()
    }
    pub(super) fn paint(self, gfx: &Rc<Gfx>, plate: &Plate, bounds: RECT) -> Result<Layer> {
        let (w, h) = ((bounds.right - bounds.left) as u32, (bounds.bottom - bounds.top) as u32);
        let layer = gfx.layer()?;
        let bitmap = Bitmap::new(w, h, self.pixels);
        let shade = if self.dark { 0x07111f } else { 0xf6f9ff };
        let radius = plate.finish.map_or(0., |f| f.radius as f32);
        layer.paint(w as f32, h as f32, 1., |p| {
            p.fill(p.area(), radius, tbetter_core::color::rgb(shade).alpha(if self.dark { 0.25 } else { 0.50 }));
            p.image(&bitmap, p.area(), 0., 1.);
        })?;
        let pad = (20. * plate.scale).ceil();
        layer.visual.SetOffset(Vector3 { X: pad, Y: pad, Z: 0. })?;
        let children = plate.glass.content.Children()?;
        children.InsertAtTop(&layer.visual)?;
        if self.ready.send(()).is_err() {
            let _ = children.Remove(&layer.visual);
            return Err(Error::empty());
        }
        Ok(layer)
    }
}

impl Source {
    // Refresh dynamic commands without repainting the same label layer on every hover tick.
    pub(super) fn refresh(&mut self, h: HWND, thread: u32, bounds: RECT) {
        if self.checked.elapsed() >= Duration::from_millis(300) {
            if !self.attach(h, thread, bounds) && self.previous.take().is_some() && active(h, thread, bounds) {
                // A dynamic popup may have repainted only part of its redirected bitmap.
                // Restore native labels before discarding the last good foreground.
                let _ = unsafe { SetLayeredWindowAttributes(h, COLORREF(0), menu_alpha(self.opacity), LWA_ALPHA) };
                let (ready, _) = sync_channel(1);
                let _ = self.tx.send(Frame { pixels: Vec::new(), ready, dark: false });
                self.link.wake();
            }
        }
    }
    pub(super) fn attach(&mut self, h: HWND, thread: u32, bounds: RECT) -> bool {
        self.checked = std::time::Instant::now();
        let (w, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        if !active(h, thread, bounds) || unsafe { GetWindowLongW(h, GWL_EXSTYLE) } & WS_EX_LAYERED.0 as i32 == 0 {
            return false;
        }
        let Some(mut pixels) = read_popup(h, w, height) else { return false };
        use std::hash::Hasher;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        hash.write(&pixels);
        let key = hash.finish();
        if self.previous == Some(key) {
            return true;
        }
        let mut dark = false;
        if !mask(&mut pixels, w as usize, height as usize, &mut dark)
            || !complete_popup(h, bounds, &pixels)
            || !active(h, thread, bounds)
        {
            return false;
        }
        let (ready, rx) = sync_channel(1);
        if self.tx.send(Frame { pixels, ready, dark }).is_err() {
            return false;
        }
        self.link.wake();
        if rx.recv_timeout(Duration::from_millis(120)).is_err() || !active(h, thread, bounds) {
            return false;
        }
        // Windows still receives every input. Its own highlight is faint over
        // the rounded selection, while the glass supplies most of the tint.
        if self.previous.is_none()
            && unsafe { SetLayeredWindowAttributes(h, COLORREF(0), native_share(self.opacity), LWA_ALPHA) }.is_err()
        {
            return false;
        }
        self.previous = Some(key);
        true
    }
}

// A non-empty bitmap alone is insufficient. Explorer can expose the top of
// the popup while the bottom rows are still unpainted. Check the foreground
// inside every visible command, excluding separators, row outlines and icons.
fn complete_popup(h: HWND, bounds: RECT, pixels: &[u8]) -> bool {
    let mut info = MENUBARINFO { cbSize: size_of::<MENUBARINFO>() as u32, ..Default::default() };
    unsafe {
        if GetMenuBarInfo(h, OBJID_CLIENT, 0, &mut info).is_err() || info.hMenu.is_invalid() {
            return false;
        }
        let count = GetMenuItemCount(Some(info.hMenu));
        if !(1..=512).contains(&count) {
            return false;
        }
        let mut checked = false;
        for i in 0..count as u32 {
            let state = GetMenuState(info.hMenu, i, MF_BYPOSITION);
            if state == u32::MAX {
                return false;
            }
            if state & MF_SEPARATOR.0 != 0 {
                continue;
            }
            let mut rect = RECT::default();
            if GetMenuItemRect(Some(h), info.hMenu, i, &mut rect).is_err() {
                return false;
            }
            if rect.bottom <= bounds.top || rect.top >= bounds.bottom {
                continue;
            }
            if !row_has_label(bounds, rect, pixels) {
                return false;
            }
            checked = true;
        }
        checked
    }
}
fn row_has_label(bounds: RECT, row: RECT, pixels: &[u8]) -> bool {
    let w = bounds.right - bounds.left;
    let h = bounds.bottom - bounds.top;
    let inset = ((row.bottom - row.top) / 6).max(2);
    let ymin = (row.top - bounds.top + inset).max(0);
    let ymax = (row.bottom - bounds.top - inset).min(h);
    let x0 = (row.left - bounds.left + (row.bottom - row.top).min(w / 5)).max(0);
    let x1 = (row.right - bounds.left - 12).min(w);
    let mut strokes = 0;
    for y in ymin..ymax {
        for x in x0..x1 {
            let a = pixels[((y * w + x) * 4 + 3) as usize];
            if a >= 48 {
                strokes += 1;
                if strokes >= 5 {
                    return true;
                }
            }
        }
    }
    false
}

fn native_share(opacity: u8) -> u8 {
    let t = (opacity.clamp(60, 100) - 60) as f32 / 40.;
    (20. + 235. * t * t).round() as u8
}

fn read_popup(h: HWND, w: i32, height: i32) -> Option<Vec<u8>> {
    if w < 32 || height < 12 || w.checked_mul(height)? > 1_500_000 {
        return None;
    }
    unsafe {
        let src = GetWindowDC(Some(h));
        if src.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(Some(src));
        let mut result = None;
        if !dc.is_invalid() {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old = SelectObject(dc, bitmap.into());
                if !old.is_invalid() {
                    if !bits.is_null()
                        && BitBlt(dc, 0, 0, w, height, Some(src), 0, 0, SRCCOPY).is_ok()
                        && GdiFlush().as_bool()
                    {
                        result =
                            Some(std::slice::from_raw_parts(bits.cast::<u8>(), (w * height * 4) as usize).to_vec());
                    }
                    SelectObject(dc, old);
                }
                let _ = DeleteObject(bitmap.into());
            }
            let _ = DeleteDC(dc);
        }
        ReleaseDC(Some(h), src);
        result
    }
}

// Reject translucent, textured and owner-drawn surfaces without a dominant
// neutral background. Convert ClearType fringes to neutral coverage and keep
// opaque colored app artwork. Edges and the focus ring belong to Windows.
fn mask(pixels: &mut [u8], w: usize, h: usize, is_dark: &mut bool) -> bool {
    if w < 32 || h < 12 || pixels.len() != w * h * 4 {
        return false;
    }
    let mut hist = [0usize; 256];
    for p in pixels.chunks_exact(4).step_by(3) {
        if p[0].abs_diff(p[1]) <= 3 && p[1].abs_diff(p[2]) <= 3 {
            hist[p[1] as usize] += 1;
        }
    }
    let (bg, _) = hist.iter().enumerate().max_by_key(|e| *e.1).unwrap();
    // A keyboard-opened submenu may already have its first item selected.
    // Include the neighboring shade used by Windows for that row.
    let count: usize = hist[bg.saturating_sub(12)..=(bg + 12).min(255)].iter().sum();
    if count * 6 < w * h || !(16..=86).contains(&bg) && bg < 218 {
        return false;
    }
    let dark = bg < 128;
    *is_dark = dark;
    let mut ink = 0;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        // Native selection outlines often span almost the entire row.
        let line = row.chunks_exact(4).step_by(4).filter(|p| bg.abs_diff(p[1] as usize) > 40).count() * 5 > w;
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            if line || x < 10 || x + 10 >= w || y < 3 || y + 3 >= h {
                p.fill(0);
                continue;
            }
            let hi = p[0].max(p[1]).max(p[2]);
            let lo = p[0].min(p[1]).min(p[2]);
            if hi - lo > 50 && (x < 33 || x > w - 29) {
                p[3] = 255;
                ink += 1;
                continue;
            }
            let l = (p[0] as usize + 2 * p[1] as usize + p[2] as usize) / 4;
            let coverage = if dark { l.saturating_sub(bg) * 255 / (255 - bg) } else { bg.saturating_sub(l) * 255 / bg };
            if coverage <= 16 {
                p.fill(0);
                continue;
            }
            if coverage > 120 {
                ink += 1
            }
            let a = (coverage * 110 / 100).min(255) as u8;
            let v = if dark { a } else { 0 };
            p.copy_from_slice(&[v, v, v, a]);
        }
    }
    ink >= 10 && ink * 4 < w * h
}

#[cfg(test)]
mod tests {
    use super::*;
    fn extract(pixels: &mut [u8], w: usize, h: usize) -> bool {
        mask(pixels, w, h, &mut false)
    }
    #[test]
    fn a_preselected_short_submenu_keeps_both_labels() {
        let mut b = vec![44; 158 * 50 * 4];
        b[..158 * 25 * 4].fill(53);
        for y in [12, 36] {
            b[(y * 158 + 36) * 4..(y * 158 + 70) * 4].fill(255);
        }
        assert!(extract(&mut b, 158, 50));
        for y in [12, 36] {
            assert_eq!(b[(y * 158 + 43) * 4 + 3], 255);
            assert_eq!(b[(y * 158 + 94) * 4 + 3], 0);
        }
    }
    #[test]
    fn text_is_opaque_but_native_outline_is_subdued() {
        for (bg, fg) in [(44u8, 255u8), (250, 0)] {
            let mut pixels = vec![bg; 80 * 28 * 4];
            for x in 0..80 {
                pixels[(4 * 80 + x) * 4..(4 * 80 + x + 1) * 4].fill(fg);
            }
            for x in 25..45 {
                pixels[(12 * 80 + x) * 4..(12 * 80 + x + 1) * 4].fill(fg);
            }
            assert!(extract(&mut pixels, 80, 28));
            assert_eq!(pixels[(4 * 80 + 27) * 4 + 3], 0);
            assert_eq!(pixels[(12 * 80 + 27) * 4 + 3], 255);
            assert_eq!(pixels[(14 * 80 + 27) * 4 + 3], 0);
        }
        assert!(native_share(65) < 32);
        assert_eq!(native_share(100), 255);
    }
    #[test]
    fn partial_explorer_bitmap_keeps_native_commands_readable() {
        let bounds = RECT { left: -300, top: 140, right: -100, bottom: 500 };
        let mut pixels = vec![44; 200 * 360 * 4];
        for i in 0..8 {
            let offset = (i * 24 + 12) * 200 + 40;
            pixels[offset * 4..(offset + 40) * 4].fill(255);
        }
        assert!(extract(&mut pixels, 200, 360));
        let row = |i: i32| RECT { left: -297, top: 140 + i * 24, right: -103, bottom: 164 + i * 24 };
        assert!(row_has_label(bounds, row(7), &pixels));
        assert!(!row_has_label(bounds, row(8), &pixels));
        assert!(!row_has_label(bounds, row(14), &pixels));
    }
    #[test]
    fn unreadable_surfaces_keep_the_native_foreground() {
        for bg in [0, 44, 128, 255] {
            assert!(!extract(&mut vec![bg; 80 * 28 * 4], 80, 28))
        }
    }
}
