//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

/// One live thumbnail per display. DirectComposition interpolates all frames, so
/// the shell only needs to wake when it is time to release the thumbnail.
struct Flight {
    pic: Pic,
    until: std::time::Instant,
    opening: bool,
}

fn curve(from: f32, to: f32, duration: f32, velocity: f32) -> [f32; 4] {
    let d = to - from;
    [from, d * velocity / duration, d * (3.0 - 2.0 * velocity) / duration.powi(2), d * (velocity - 2.0) / duration.powi(3)]
}

fn animate(tree: &Tree, pic: &Pic, frame: Rect, icon: Rect, opening: bool, seconds: f32) -> Result<()> {
    let page = pic.page.as_ref().unwrap();
    unsafe {
        let animation = |from, to, speed| -> Result<IDCompositionAnimation> {
            let a = tree.dev.CreateAnimation()?;
            let [c, l, q, b] = curve(from, to, seconds, speed);
            a.AddCubic(0., c, l, q, b)?;
            a.End(seconds as f64, to)?;
            Ok(a)
        };
        let transform = tree.dev.CreateMatrixTransform()?;
        let axis = |large, small| if opening { animation(small, large, 2.4) } else { animation(large, small, 0.45) };
        let (w, h) = (pic.fills.w / pic.k, pic.fills.h / pic.k);
        let small = (icon.w / w).min(icon.h / h);
        transform.SetMatrixElement(0, 0, &axis(frame.w / w, small)?)?;
        transform.SetMatrixElement(1, 1, &axis(frame.h / h, small)?)?;
        transform.SetMatrixElement(2, 0, &axis(frame.x, icon.cx() - w * small * 0.5)?)?;
        transform.SetMatrixElement(2, 1, &axis(frame.y, icon.cy() - h * small * 0.5)?)?;
        page.SetTransform(&transform)?;
        let blend = tree.dev.CreateEffectGroup()?;
        let opacity = tree.dev.CreateAnimation()?;
        let (hold, initial) = if opening { (0.46, 0.94) } else { (0.69, 1.0) };
        let delay = hold * seconds;
        opacity.AddCubic(0., initial, 0., 0., 0.)?;
        let [c, l, q, b] = curve(initial, 0., seconds - delay, 0.);
        opacity.AddCubic(delay as f64, c, l, q, b)?;
        opacity.End(seconds as f64, 0.)?;
        blend.SetOpacity(&opacity)?;
        page.SetEffect(&blend)?;
        tree.dev.Commit()
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    flight: Option<Flight>,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    k: f32,
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![], flight: None }
    }
    pub fn fly(&mut self, window: isize, frame: Rect, icon: Rect, opening: bool) -> Option<std::time::Instant> {
        if let Some(old) = &self.flight {
            if old.pic.source == window && old.opening == opening && old.until > std::time::Instant::now() {
                return Some(old.until);
            }
        }
        if frame.w < 100. || frame.h < 80. || shared().is_none() { return None; }
        let seconds = if opening { 0.185 } else { 0.235 };
        self.end_flight();
        let pic = self.add(window, frame, 11.)?;
        if pic.page.is_none() {
            self.drop_pic(pic);
            return None;
        }
        let tree = self.tree.as_ref()?;
        if animate(tree, &pic, frame, icon, opening, seconds).is_err() {
            self.drop_pic(pic);
            unsafe { let _ = self.tree.as_ref()?.dev.Commit(); }
            return None;
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs_f32(seconds + 0.017);
        self.flight = Some(Flight { pic, until, opening });
        Some(until)
    }

    pub fn end_flight(&mut self) {
        if let Some(flight) = self.flight.take() {
            self.drop_pic(flight.pic);
            if let Some(t) = &self.tree {
                unsafe { let _ = t.dev.Commit(); }
            }
        }
    }

    fn tree(&mut self) -> Option<&Tree> {
        if self.tree.is_none() {
            self.tree = unsafe {
                (|| -> Result<Tree> {
                    let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                    let _target = dev.CreateTargetForHwnd(self.win, true)?;
                    let host = dev.CreateVisual()?;
                    _target.SetRoot(&host)?;
                    Ok(Tree { dev, host, _target })
                })()
                .ok()
            };
        }
        self.tree.as_ref()
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        if self.shown.len() == list.len() && self.shown.iter().zip(list).all(|(a, b)| a.source == b.0 && a.at == b.1) {
            return;
        }
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => self.add(*source, *at, radius),
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    pub fn clear(&mut self) {
        if self.shown.is_empty() {
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round(), (h * k).round());
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if let (Some(f), Some(t)) = (shared(), self.tree()) {
                const ENABLE_3D: u32 = 0x400_0000;
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                    rcDestination: whole,
                    rcSource: whole,
                    opacity: 255,
                    fVisible: true.into(),
                    ..Default::default()
                };
                let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                    let v = IUnknown::from_raw(v);
                    if let Ok(page) = place(t, &v, q, k, (w, h), radius) {
                        let _ = DwmUnregisterThumbnail(plain);
                        return Some(Pic { source: src, at, fills: q, k, id, page: Some(page) });
                    }
                    let _ = DwmUnregisterThumbnail(id);
                }
            }
            let p = Pic { source: src, at, fills: q, k, id: plain, page: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put();
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2 { M11: self.k, M12: 0.0, M21: 0.0, M22: self.k, M31: q.x, M32: q.y }),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, k: f32, size: (f32, f32), radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(size.0)?;
        clip.SetBottom2(size.1)?;
        let q = radius / k;
        clip.SetTopLeftRadiusX2(q)?;
        clip.SetTopLeftRadiusY2(q)?;
        clip.SetTopRightRadiusX2(q)?;
        clip.SetTopRightRadiusY2(q)?;
        clip.SetBottomLeftRadiusX2(q)?;
        clip.SetBottomLeftRadiusY2(q)?;
        clip.SetBottomRightRadiusX2(q)?;
        clip.SetBottomRightRadiusY2(q)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x, M32: at.y })?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.end_flight();
        self.clear();
    }
}

#[test]
fn easing_arrives_at_rest_without_overshoot() {
    for velocity in [0.0, 0.45, 2.4] {
        let [c,l,q,b] = curve(-833., 924., 0.235, velocity);
        let at = |t: f32| c + t * (l + t * (q + t * b));
        let end = 0.235;
        assert_eq!(at(0.), -833.);
        assert!((at(end)-924.).abs() < 0.002);
        assert!((l + 2.*q*end + 3.*b*end*end).abs() < 0.02);
        for n in 1..=100 {
            assert!(at(end * n as f32 / 100.) >= at(end * (n-1) as f32 / 100.));
        }
    }
}
