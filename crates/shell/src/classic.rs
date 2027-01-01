//! A click-through piece of TBetter glass immediately behind a native popup.
//! Windows owns the menu, its input, text, icons, hover, accessibility and commands.
mod liquid;
mod ink;
use liquid::{Finish, Hover};
use crate::state::State;
use tbetter_compose::{Backdrop, Gfx, Glass, GlassStyle, Shape};
use tbetter_core::rect;
use tbetter_platform::util::{hwnd, id};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

struct Host(HWND);
impl Drop for Host {
    fn drop(&mut self) {
        crate::win::destroy(id(self.0));
    }
}

pub struct Menu {
    pub id: isize,
    thread: u32,
    bounds: RECT,
    monitor: isize,
    plate: Plate,
    _lifetime: Sender<()>,
    worker: JoinHandle<()>,
    frames: Option<Receiver<ink::Frame>>,
    foreground: Option<tbetter_compose::Layer>,
}

/// Only the passive, click-through visual is reusable. A lifetime channel and
/// worker belong to one particular native popup and are never cached.
pub struct Plate {
    glass: Glass,
    _target: DesktopWindowTarget,
    host: Host,
    size: (i32, i32),
    scale: f32,
    finish: Option<Finish>,
    hover: Option<windows::UI::Composition::ShapeVisual>,
}

#[derive(Default)]
pub struct Menus {
    pub open: Vec<Menu>,
    spare: Vec<Plate>,
}
impl Menus {
    /// Menu rectangles are in virtual desktop pixels. The GPU samples local
    /// pixels from the monitor, excluding the shadow padding of the host.
    pub fn frost(&self, monitor: isize, x: i32, y: i32, panes: &mut Vec<tbetter_frost::Pane>, excluded: &mut Vec<isize>) {
        for m in self.open.iter().filter(|m| m.monitor == monitor) {
            let plate = &m.plate;
            let Some(finish) = plate.finish.filter(|f| f.frosted && f.opacity < 100) else {continue};
            let Some((brush, dark, tint, strength, border)) = plate.glass.gpu_surface() else {continue};
            let edge = if finish.border == 0 { 0 } else { plate.scale.ceil() as i32 };
            let b = m.bounds;
            let rect = menu_rect(b, x, y, edge);
            let radius = plate.glass.target().radius;
            panes.push(tbetter_frost::Pane { brush, rect, radius, scale: plate.scale, dark, tint, strength, border });
            excluded.extend([id(plate.host.0), m.id]);
        }
    }
    pub fn paint_labels(&mut self, gfx: &Rc<Gfx>) {
        for menu in &mut self.open {
            let Some(frame) = menu.frames.as_ref().and_then(|r| r.try_recv().ok()) else { continue };
            if !menu.active() { continue; }
            if frame.clear() {
                if let Some(old) = menu.foreground.take() {
                    if let Ok(children) = menu.plate.glass.content.Children() { let _ = children.Remove(&old.visual); }
                }
            } else if let Ok(layer) = frame.paint(gfx, &menu.plate, menu.bounds) {
                if let Some(old) = menu.foreground.replace(layer) {
                    if let Ok(children) = menu.plate.glass.content.Children() {
                        let _ = children.Remove(&old.visual);
                    }
                }
            }
        }
    }
    pub fn clear(&mut self) {
        self.open.clear();
        self.expire();
    }
    pub fn expire(&mut self) {
        self.spare.clear();
    }
    pub fn reap(&mut self, closed: Option<isize>) -> bool {
        let mut cached = false;
        for i in (0..self.open.len()).rev() {
            if Some(self.open[i].id) == closed || !self.open[i].active() {
                let menu = self.open.swap_remove(i);
                // A root and a child cover the common case. Deeper flyouts
                // can still open independently, without growing the pool.
                if self.spare.len() < 2 && !menu.worker.is_finished() {
                    unsafe {
                        let _ = ShowWindow(menu.plate.host.0, SW_HIDE);
                    }
                    if let Some(layer) = menu.foreground {
                        if let Ok(children) = menu.plate.glass.content.Children() {
                            let _ = children.Remove(&layer.visual);
                        }
                    }
                    self.spare.push(menu.plate);
                    cached = true;
                }
            }
        }
        cached
    }
    pub fn show(&mut self, id: isize, gfx: &Rc<Gfx>, st: &State, link: &crate::jobs::Link) -> bool {
        if self.open.iter().any(|m| m.id == id) {
            return false;
        }
        if let Ok(menu) = Menu::open(id, gfx, st, &mut self.spare, link) {
            self.open.push(menu);
            true
        } else {
            false
        }
    }
}

fn same(h: HWND, thread: u32) -> bool {
    let mut class = [0; 16];
    unsafe { thread != 0 && GetWindowThreadProcessId(h, None) == thread && GetClassNameW(h, &mut class) == 6 && &class[..6] == w!("#32768").as_wide() }
}

fn active(h: HWND, thread: u32, bounds: RECT) -> bool {
    let mut r = RECT::default();
    unsafe { same(h, thread) && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && r == bounds }
}

fn radius(setting: f32, scale: f32, width: i32, height: i32) -> i32 {
    ((setting * scale).round() as i32).clamp(0, width.min(height).max(0) / 2)
}

fn menu_rect(b: RECT, x: i32, y: i32, edge: i32) -> [i32; 4] {
    [b.left - edge - x, b.top - edge - y, b.right - b.left + 2 * edge, b.bottom - b.top + 2 * edge]
}

fn menu_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(60, 100)) * 255 + 50) / 100) as u8
}

impl Menu {
    pub fn active(&self) -> bool {
        !self.worker.is_finished() && active(hwnd(self.id), self.thread, self.bounds)
    }
    fn open(menu: isize, gfx: &Rc<Gfx>, st: &State, spare: &mut Vec<Plate>, link: &crate::jobs::Link) -> Result<Self> {
        let h = hwnd(menu);
        let mut bounds = RECT::default();
        let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        let (thread, scale) = unsafe {
            let thread = GetWindowThreadProcessId(h, None);
            GetWindowRect(h, &mut bounds)?;
            if !active(h, thread, bounds) || bounds.right - bounds.left < 32 || bounds.bottom - bounds.top < 16 {
                return Err(Error::empty());
            }
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as _), Default::default())?;
            if hc.dwFlags.contains(HCF_HIGHCONTRASTON) {
                return Err(Error::empty());
            }
            let scale = GetDpiForWindow(h).max(96) as f32 / 96.;
            (thread, scale)
        };
        let (w, hgt) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let r = radius(st.cfg.look.menu_radius, scale, w, hgt);
        let pad = (20. * scale).ceil() as i32;
        let (width, height) = (w + 2 * pad, hgt + 2 * pad);
        let size = (width, height);
        let alpha = menu_alpha(st.cfg.look.menu_opacity);
        let look = &st.cfg.look;
        let finish = look.menu_liquid.then_some(Finish { radius: r, refraction: look.menu_refraction, border: look.menu_border, dark: st.pal.dark, opacity: look.menu_opacity, frosted: look.glass == tbetter_core::config::Glass::FrostedGlass });
        let reuse = spare.iter().position(|v| v.scale == scale && v.size == size && v.finish == finish)
            .or_else(|| spare.iter().position(|v| v.scale == scale && v.finish.is_none() && finish.is_none()));
        let mut plate = if let Some(i) = reuse {
            let mut plate = spare.swap_remove(i);
            if plate.size != size {
                plate.glass.resize_overlay(width as f32, height as f32)?;
                plate.size = size;
            }
            plate
        } else {
            let host = unsafe {
                let flags = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
                let host = Host(CreateWindowExW(flags, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, None, None)?);
                SetLayeredWindowAttributes(host.0, COLORREF(0), 255, LWA_ALPHA)?;
                let on = BOOL(1);
                DwmSetWindowAttribute(host.0, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4)?;
                host
            };
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(host.0, false)? };
            let glass = Glass::new(gfx, (width as f32, height as f32))?;
            // Most of the tint is supplied by Windows' own menu surface. Keep the
            // native foreground opaque enough for disabled text and multicolour icons.
            let mut pal = st.pal;

            let tint = 0.08;
            pal.tint = (pal.tint.0.alpha(tint), pal.tint.1.alpha(tint + 0.09));
            let style = GlassStyle::new(gfx, Backdrop::Live, scale, (0.6, 1.0), (0., 1.))?;
            glass.style(&style, &pal)?;
            glass.show()?;
            target.SetRoot(&glass.root)?;
            if let Some(style) = finish {
                let _ = style.decorate(&glass, scale);
            }
            Plate { glass, _target: target, host, size, scale, finish, hover: None }
        };
        // Each worker owns its own geometry, even for a quickly reopened menu.
        if let Some(old) = plate.hover.take() {
            plate.glass.content.Children()?.Remove(&old)?;
        }
        let mut hover = None;
        if finish.is_some() && look.menu_hover && alpha < 255 {
            if let Ok((row, layer)) = Hover::new(gfx, &plate.glass, size, pad as f32, scale, st.pal.dark) {
                plate.hover = Some(layer);
                hover = Some(row);
            }
        }
        let edge = if finish.is_some_and(|f| f.border == 0) { 0. } else { scale.ceil() };
        let origin = pad as f32 - edge;
        plate.glass.move_to(Shape { rect: rect(origin, origin, w as f32 + 2. * edge, hgt as f32 + 2. * edge), radius: if r == 0 { 0. } else { r as f32 + edge } }, None)?;

        if !active(h, thread, bounds) {
            return Err(Error::empty());
        }
        unsafe {
            SetWindowPos(plate.host.0, Some(h), bounds.left - pad, bounds.top - pad, width, height, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOOWNERZORDER)?;
        }
        // Style changes can synchronously call the menu's owning thread. Never
        // wait for that application on the taskbar or search input thread.
        let (lifetime, rx) = channel();
        let (ink, frames) = if finish.is_some_and(|f| f.frosted && f.opacity < 100) {
            let (ink, frames) = ink::pair(link, look.menu_opacity);
            (Some(ink), Some(frames))
        } else { (None, None) };
        let worker = Builder::new().name("menu".into()).stack_size(256 * 1024).spawn(move || apply(menu, thread, bounds, r, alpha, rx, hover, ink)).map_err(|_| Error::empty())?;
        let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
        Ok(Self { id: menu, thread, bounds, monitor, plate, _lifetime: lifetime, worker, frames, foreground: None })
    }
}

fn apply(menu: isize, thread: u32, bounds: RECT, r: i32, alpha: u8, rx: Receiver<()>, hover: Option<Hover>, mut ink: Option<ink::Source>) {
    let h = hwnd(menu);
    let layered = WS_EX_LAYERED.0 as i32;
    // Windows briefly owns the layered style while fading a popup in. Leave
    // permanently layered popups to the application that already styles them.
    for _ in 0..32 {
        if !active(h, thread, bounds) {
            return;
        }
        if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } & layered == 0 {
            break;
        }
        if rx.recv_timeout(Duration::from_millis(12)) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
    unsafe {
        if !active(h, thread, bounds) || !matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
            return;
        }
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        if ex == 0 || ex & layered != 0 || SetWindowLongW(h, GWL_EXSTYLE, ex | layered) == 0 {
            return;
        }
        let mut old = None;
        let mut clipped = false;
        // A color key would turn menu backgrounds into click-through holes.
        if SetLayeredWindowAttributes(h, COLORREF(0), alpha, LWA_ALPHA).is_ok() {
            let saved = CreateRectRgn(0, 0, 0, 0);
            if !saved.is_invalid() {
                if GetWindowRgn(h, saved) == RGN_ERROR {
                    let _ = DeleteObject(saved.into());
                } else {
                    old = Some(saved);
                }
                let w = bounds.right - bounds.left;
                let height = bounds.bottom - bounds.top;
                let region = if r == 0 { CreateRectRgn(0, 0, w, height) } else { CreateRoundRectRgn(0, 0, w + 1, height + 1, 2 * r, 2 * r) };
                if !region.is_invalid() {
                    clipped = SetWindowRgn(h, Some(region), true) != 0;
                    if !clipped {
                        let _ = DeleteObject(region.into());
                    }
                }
            }
            let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_ERASE);
            if let Some(source) = ink.as_mut() {
                // Allow slow shell extensions to finish painting while native labels stay readable.
                for wait in [5, 16, 48, 100] {
                    if rx.recv_timeout(Duration::from_millis(wait)) != Err(RecvTimeoutError::Timeout) { break; }
                    if source.attach(h, thread, bounds) { break; }
                }
            }
            if let Some(row) = hover {
                row.follow(h, thread, bounds, &rx, ink.as_mut());
            } else if let Some(source) = ink.as_mut() {
                while rx.recv_timeout(Duration::from_millis(320)) == Err(RecvTimeoutError::Timeout) && active(h,thread,bounds) {
                    source.refresh(h,thread,bounds);
                }
            } else {
                let _ = rx.recv();
            }
        }
        // Normally the popup has already been destroyed. If TBetter is switched
        // off mid-menu, give Windows back exactly the region we borrowed.
        if same(h, thread) {
            if clipped && SetWindowRgn(h, old, true) != 0 {
                old = None;
            }
            let current = GetWindowLongW(h, GWL_EXSTYLE);
            if current & layered != 0 {
                SetWindowLongW(h, GWL_EXSTYLE, current & !layered);
                let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_ERASE);
            }
        }
        if let Some(saved) = old {
            let _ = DeleteObject(saved.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_prism_graph_builds() -> Result<()> {
        use windows::Win32::System::WinRT::*;
        static STAYS: std::sync::Once = std::sync::Once::new();
        STAYS.call_once(|| { let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() }; });
        let _queue = unsafe { CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA,
        })? };
        let gfx = Gfx::new()?;
        let glass = Glass::new(&gfx, (320., 440.))?;
        glass.refract(6.)?;
        let f = Finish { radius: 6, refraction: 85, border: 55, dark: true, opacity: 65, frosted: true };
        f.decorate(&glass, 1.)?;
        let (hover, _) = Hover::new(&gfx, &glass, (320, 440), 20., 1., true)?;
        drop(hover);
        Ok(())
    }
    #[test]
    fn opacity_percent_preserves_contrast_and_can_be_fully_opaque() {
        assert_eq!(menu_alpha(60), 153);
        assert_eq!(menu_alpha(82), 209);
        assert_eq!(menu_alpha(100), 255);
    }
    #[test]
    fn popup_samples_the_correct_monitor_without_shadow_padding() {
        let left = RECT {left:-1020, top:645, right:-840, bottom:770};
        assert_eq!(menu_rect(left,-1680,0,0),[660,645,180,125]);
        let portrait = RECT {left:2110, top:645, right:2290, bottom:770};
        assert_eq!(menu_rect(portrait,1920,-292,1),[189,936,182,127]);
        assert_eq!(menu_rect(portrait,1920,-292,0),[190,937,180,125]);
    }
    #[test]
    fn menu_corners_scale_and_fit_short_submenus() {
        assert_eq!(radius(0., 1.5, 120, 40), 0);
        assert_eq!(radius(10., 1.5, 220, 175), 15);
        assert_eq!(radius(18., 2., 180, 30), 15);
    }
}
