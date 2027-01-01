//! Per-monitor tiling for ordinary, restored application windows.
use super::{Win, class, from, fullscreen, hwnd, pid};
use crate::util;
use tbetter_core::{Rect, rect};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Id = isize;

#[derive(Clone, Default)]
struct Desktop {
    order: Vec<Id>,
    mode: u8,
    // Binary tree indices keep a split stable when its parent moves.
    ratios: HashMap<usize, f32>,
}

#[derive(Clone, Copy)]
struct Drag {
    id: Id,
    start: Rect,
}

impl Drag {
    fn resizing(self, r: Rect) -> bool {
        (r.w - self.start.w).abs() > 2.0 || (r.h - self.start.h).abs() > 2.0
    }
}

impl Desktop {
    fn swap_at(&mut self, id: Id, area: Rect, x: f32, y: f32) {
        let Some(index) = self.order.iter().position(|h| *h == id) else { return };
        let targets = self.layout(area, None);
        if let Some(other) = targets.iter().position(|(_, r)| r.contains(x, y)) {
            self.order.swap(index, other);
        }
    }

    fn layout(&mut self, area: Rect, resize: Option<(Drag, Rect)>) -> Vec<(Id, Rect)> {
        let mut out = Vec::new();
        if !self.order.is_empty() {
            self.divide(1, 0, self.order.len(), area.inset(7.0, 7.0), resize, &mut out);
        }
        out
    }

    fn divide(&mut self, node: usize, start: usize, end: usize, area: Rect, resize: Option<(Drag, Rect)>, out: &mut Vec<(Id, Rect)>) {
        let count = end - start;
        if count == 1 {
            out.push((self.order[start], area));
            return;
        }
        let across = match self.mode { 1 if area.w >= count as f32 * 350. => true, 2 if area.h >= count as f32 * 220. => false, _ => area.w >= area.h };
        let mid = start + if self.mode != 0 { count.div_ceil(2) } else if count <= 4 { 1 } else { count.div_ceil(2) };
        let (origin, length, min_size) = if across { (area.x, area.w, 340.0) } else { (area.y, area.h, 210.0) };
        let gap = 7.0;
        let room = length - gap;
        let ratio = self.ratios.entry(node).or_insert(0.5);
        if let Some((drag, current)) = resize {
            // Only the split whose boundary the user grabbed should change.
            let boundary = origin + (room * *ratio).round();
            let edges = |r: Rect| if across { [r.right(), r.x - gap] } else { [r.bottom(), r.y - gap] };
            for (previous, now) in edges(drag.start).into_iter().zip(edges(current)) {
                if (previous - boundary).abs() <= 4.0 && (previous - now).abs() > 1.0 {
                    *ratio = (now - origin) / room;
                }
            }
        }
        let min = (min_size / room).min(0.5);
        *ratio = ratio.clamp(min, 1.0 - min);
        let mut second = area;
        let size = (room * *ratio).round();
        let first = if across {
            let first = second.cut_left(size);
            second.cut_left(gap);
            first
        } else {
            let first = second.cut_top(size);
            second.cut_top(gap);
            first
        };
        let in_first = resize.is_some_and(|(drag, _)| self.order[start..mid].contains(&drag.id));
        self.divide(node * 2, start, mid, first, resize.filter(|_| in_first), out);
        self.divide(node * 2 + 1, mid, end, second, resize.filter(|_| !in_first), out);
    }
}

#[derive(Clone, Copy)]
struct Frame {
    visible: Rect,
    outer: Rect,
}

fn frame(id: Id) -> Option<Frame> {
    unsafe {
        let w = hwnd(id);
        let mut outer = RECT::default();
        GetWindowRect(w, &mut outer).ok()?;
        let mut visible = outer;
        let _ = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut visible as *mut _ as _, size_of::<RECT>() as u32);
        Some(Frame { visible: from(visible), outer: from(outer) })
    }
}

fn eligible(id: Id) -> bool {
    can_move(id) && !matches!(class(hwnd(id)).as_str(), "#32770" | "TBetterShell" | "Windows.UI.Core.CoreWindow")
}

// The class was already checked at the start of the transition. Check changing
// styles, owner, visibility and process identity on each frame.
fn can_move(id: Id) -> bool {
    unsafe {
        let w = hwnd(id);
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        style.contains(WS_THICKFRAME | WS_MAXIMIZEBOX)
            && (ex & (WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE)).0 == 0
            && !IsZoomed(w).as_bool()
            && !IsIconic(w).as_bool()
            && IsWindowVisible(w).as_bool()
            && GetWindow(w, GW_OWNER).is_err()
            && (!style.contains(WS_POPUP) || fullscreen(id).is_none())
    }
}

fn work_area(monitor: Id) -> Option<Rect> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut info).as_bool().then(|| from(info.rcWork)) }
}

fn place(id: Id, start: Frame, target: Rect) {
    let r = start.outer;
    let seen = start.visible;
    let x = target.x + r.x - seen.x;
    let y = target.y + r.y - seen.y;
    let width = target.w + r.w - seen.w;
    let height = target.h + r.h - seen.h;
    unsafe {
        let _ = SetWindowPos(hwnd(id), None, x.round() as i32, y.round() as i32, width.round() as i32, height.round() as i32, SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
    }
}

struct Transition {
    started: Instant,
    frame: Frame,
    target: Rect,
    last: Rect,
    pid: u32,
}

fn interpolate(a: Rect, b: Rect, t: f32) -> Rect {
    // Accelerate gently, then settle flush with the other windows without bouncing.
    let u = t * (0.65 + t * (1.7 - 1.35 * t));
    let mix = |a: f32, b: f32| (a + (b - a) * u).round();
    rect(mix(a.x, b.x), mix(a.y, b.y), mix(a.w, b.w), mix(a.h, b.h))
}

#[derive(Default)]
pub struct Manager {
    screens: HashMap<Id, Desktop>,
    original: HashMap<Id, (u32, Frame)>,
    transitions: HashMap<Id, Transition>,
    drag: Option<Drag>,
    // Windows reports the display with the largest overlap until the move finishes.
    transfer: Option<(Id, Id, Instant)>,
    targets: HashMap<Id, Rect>,
}

impl Manager {
    pub fn change_layout(&mut self, active: Id, swap: bool) {
        for desktop in self.screens.values_mut() {
            if let Some(i)=desktop.order.iter().position(|&h| h==active) {
                if swap {
                    let j=(i+1)%desktop.order.len();
                    desktop.order.swap(i,j);
                } else {
                    desktop.mode=(desktop.mode+1)%3;
                    desktop.ratios.clear();
                }
                self.targets.clear();
                break;
            }
        }
    }
    pub fn begin(&mut self, id: Id) {
        self.transfer = None;
        self.targets.remove(&id);
        self.transitions.remove(&id);
        self.drag = frame(id).map(|f| Drag { id, start: f.visible });
    }

    pub fn preview_resize(&mut self) {
        let Some(drag) = self.drag else { return };
        let Some(current) = frame(drag.id) else {
            self.drag = None;
            return;
        };
        if !drag.resizing(current.visible) {
            return;
        }
        let Some((&monitor, desktop)) = self.screens.iter().find(|(_, d)| d.order.contains(&drag.id)) else { return };
        let Some(area) = work_area(monitor) else { return };
        // Preview against the starting split so dragging back to the original edge cancels cleanly.
        for (id, target) in desktop.clone().layout(area, Some((drag, current.visible))) {
            if id != drag.id && self.targets.get(&id) != Some(&target) && eligible(id) {
                if let Some(now) = frame(id) {
                    self.transitions.remove(&id);
                    self.targets.insert(id, target);
                    place(id, now, target);
                }
            }
        }
    }

    pub fn finish(&mut self, id: Id) {
        let Some(drag) = self.drag.take().filter(|d| d.id == id) else { return };
        let Some(current) = frame(id) else { return };
        if !eligible(id) {
            return;
        }
        let (x, y) = util::cursor();
        let monitor = util::monitor_at(x, y);
        if !drag.resizing(current.visible) && current.visible != drag.start && self.screens.iter().any(|(&m, d)| m != monitor && d.order.contains(&id)) && work_area(monitor).is_some() {
            self.transfer = Some((id, monitor, Instant::now()));
            return;
        }
        let Some(desktop) = self.screens.get_mut(&monitor) else { return };
        if !desktop.order.contains(&id) {
            return;
        }
        let Some(area) = work_area(monitor) else { return };
        if drag.resizing(current.visible) {
            desktop.layout(area, Some((drag, current.visible)));
        } else if current.visible != drag.start {
            desktop.swap_at(id, area, x as f32, y as f32);
        }
    }

    pub fn sync(&mut self, windows: &[Win], animate: bool) {
        if self.drag.is_some_and(|d| windows.iter().any(|w| w.hwnd == d.id)) {
            return;
        }
        self.drag = None;
        self.transfer = self.transfer.filter(|(_, m, t)| t.elapsed() < Duration::from_millis(450) && work_area(*m).is_some());
        let mut groups: HashMap<Id, Vec<Id>> = HashMap::new();
        self.original.retain(|id, (owner, _)| pid(hwnd(*id)) == *owner);
        for w in windows {
            if !w.minimized && eligible(w.hwnd) {
                let screen = self.transfer.filter(|(id, _, _)| *id == w.hwnd).map_or(w.monitor, |(_, m, _)| m);
                groups.entry(screen).or_default().push(w.hwnd);
            }
        }
        self.screens.retain(|id, _| groups.contains_key(id));
        self.targets.retain(|id, _| groups.values().any(|group| group.contains(id)));
        self.transitions.retain(|id, _| groups.values().any(|group| group.contains(id)));
        for (monitor, ids) in groups {
            let Some(area) = work_area(monitor) else { continue };
            let desktop = self.screens.entry(monitor).or_default();
            desktop.order.retain(|id| ids.contains(id));
            for id in ids {
                if !desktop.order.contains(&id) {
                    desktop.order.push(id);
                }
            }
            let targets = desktop.layout(area, None);
            for (id, target) in targets {
                if target.w < 300.0 || target.h < 180.0 {
                    continue;
                }
                if self.targets.get(&id) == Some(&target) {
                    continue;
                }
                let Some(start) = frame(id) else { continue };
                self.transitions.remove(&id);
                self.targets.insert(id, target);
                if start.visible == target {
                    continue;
                }
                let owner = pid(hwnd(id));
                self.original.entry(id).or_insert((owner, start));
                if animate {
                    self.transitions.insert(id, Transition { started: Instant::now(), frame: start, last: start.visible, target, pid: owner });
                } else {
                    place(id, start, target);
                }
            }
        }
    }

    pub fn moving(&self) -> bool {
        !self.transitions.is_empty()
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn step(&mut self) {
        self.transitions.retain(|id, t| {
            if pid(hwnd(*id)) != t.pid || !can_move(*id) {
                return false;
            }
            let progress = (t.started.elapsed().as_secs_f32() / 0.235).min(1.0);
            let next = interpolate(t.frame.visible, t.target, progress);
            if next != t.last {
                place(*id, t.frame, next);
                t.last = next;
            }
            next != t.target && progress < 1.0
        });
    }

    pub fn restore(&mut self) {
        for (id, (owner, original)) in self.original.drain() {
            let r = original.visible;
            let bounds = RECT { left: r.x as i32, right: r.right() as i32, top: r.y as i32, bottom: r.bottom() as i32 };
            if unsafe { MonitorFromRect(&bounds, MONITOR_DEFAULTTONULL).is_invalid() } {
                continue;
            }
            if pid(hwnd(id)) == owner && eligible(id) {
                if let Some(now) = frame(id) {
                    place(id, now, original.visible);
                }
            }
        }
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eased_open_and_reflow_keep_shared_edge() {
        let left = rect(-1680., 7., 800., 960.);
        let right = rect(-873., 7., 866., 960.);
        let to_left = rect(-1680., 7., 1024., 960.);
        let to_right = rect(-649., 7., 642., 960.);
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let a = interpolate(left, to_left, t);
            let b = interpolate(right, to_right, t);
            assert!((a.right() + 7. - b.x).abs() <= 1.);
            assert!((left.w..=to_left.w).contains(&a.w));
        }
        assert_eq!(interpolate(right, to_right, 1.), to_right);
    }

    #[test]
    fn tiles_fit_both_orientations_and_negative_origins() {
        for area in [rect(-1680.0, 0.0, 1680.0, 1050.0), rect(0.0, 0.0, 1920.0, 1080.0), rect(1920.0, -292.0, 900.0, 1600.0)] {
            for n in 1..=6 {
                let mut screen = Desktop { order: (1..=n).collect(), ..Default::default() };
                let tiles = screen.layout(area, None);
                assert_eq!(tiles.len(), n as usize);
                for (i, (_, a)) in tiles.iter().enumerate() {
                    assert!(a.x >= area.x && a.y >= area.y && a.right() <= area.right() && a.bottom() <= area.bottom());
                    assert!(a.w >= 300.0 && a.h >= 180.0);
                    for (_, b) in &tiles[..i] {
                        assert!(a.right() < b.x || b.right() < a.x || a.bottom() < b.y || b.bottom() < a.y);
                    }
                }
            }
        }
    }

    #[test]
    fn swap_on_portrait_screen_preserves_remaining_slots() {
        let mut screen = Desktop { order: vec![1, 2, 3], ..Default::default() };
        let area = rect(1920.0, -292.0, 900.0, 1600.0);
        let target = screen.layout(area, None)[2].1;
        screen.swap_at(1, area, target.cx(), target.cy());
        assert_eq!(screen.order, [3, 2, 1]);
        screen.swap_at(1, area, 0., 0.);
        assert_eq!(screen.order, [3, 2, 1]);
    }

    #[test]
    fn shared_edge_resize_survives_relayout() {
        let mut desktop = Desktop { order: vec![1, 2, 3], ..Default::default() };
        let area = rect(0.0, 0.0, 1920.0, 1080.0);
        let start = desktop.layout(area, None)[0].1;
        let resized = Rect { w: start.w + 100.0, ..start };
        let changed = desktop.layout(area, Some((Drag { id: 1, start }, resized)));
        assert_eq!(changed[0].1, resized);
        assert_eq!(changed[1].1.x, resized.right() + 7.0);
        assert_eq!(changed[2].1.x, changed[1].1.x);
        assert_eq!(desktop.layout(area, None), changed);
    }
}
