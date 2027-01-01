//! Save app identities and normalized monitor coordinates, never titles or command lines.
use crate::app::{file, App, Tick};
use serde::{Deserialize, Serialize};
use tbetter_core::{rect, store, Rect};
use tbetter_platform::{apps, util, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsZoomed};

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Space {
    pub windows: Vec<Place>,
    pub quiet: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pages: Vec<String>,
}
#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Place {
    app: String,
    screen: String,
    at: [f32; 4],
    max: bool,
}
#[derive(Default)]
pub struct Restore {
    todo: Vec<Place>,
    used: Vec<isize>,
    asked: Vec<String>,
    deadline: Option<Instant>,
    missed: usize,
}
impl Restore {
    pub fn is_idle(&self) -> bool {
        self.deadline.is_none()
    }
}
fn target(m: &util::Monitor, at: [f32; 4]) -> Rect {
    let [x, y, w, h] = at;
    let (mw, mh) = (m.w as f32, m.h as f32);
    let w = (w * mw).clamp(140f32.min(mw), mw);
    let h = (h * mh).clamp(80f32.min(mh), mh);
    rect(m.x as f32 + (x * mw).clamp(0., mw - w), m.y as f32 + (y * mh).clamp(0., mh - h), w, h)
}
pub fn valid_page(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    s.len() <= 2048
        && host.contains('.')
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !s.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\'))
}
fn can_start(st: &crate::state::State, id: &str) -> bool {
    st.apps.iter().any(|a| a.id == id)
        || st.pins().iter().any(|a| a == id)
        || (std::path::Path::new(id).is_absolute() && id.to_ascii_lowercase().ends_with(".exe") && std::path::Path::new(id).is_file())
}
impl App {
    pub fn capture(&self) -> Vec<Place> {
        let screens = util::monitors();
        self.st
            .wins
            .iter()
            .filter(|w| !w.minimized)
            .filter_map(|w| {
                let app = self.st.owner.get(&w.hwnd)?.clone();
                if app.is_empty() || !can_start(&self.st, &app) {
                    return None;
                }
                let screen = screens.iter().find(|s| s.id == w.monitor)?;
                let mut r = RECT::default();
                let max = unsafe {
                    GetWindowRect(util::hwnd(w.hwnd), &mut r).ok()?;
                    IsZoomed(util::hwnd(w.hwnd)).as_bool()
                };
                let (mw, mh) = (screen.w as f32, screen.h as f32);
                if r.right <= r.left || r.bottom <= r.top {
                    return None;
                }
                Some(Place {
                    app,
                    screen: screen.name.clone(),
                    max,
                    at: [(r.left - screen.x) as f32 / mw, (r.top - screen.y) as f32 / mh, (r.right - r.left) as f32 / mw, (r.bottom - r.top) as f32 / mh],
                })
            })
            .take(48)
            .collect()
    }
    pub fn auto_session(&mut self) {
        if !self.st.cfg.general.remember_session || self.run.trial || self.run.hands_off || self.st.desk.restore.deadline.is_some() {
            return;
        }
        let w = self.capture();
        if w.is_empty() || w == self.st.desk.last {
            return;
        }
        if store::save(&file("session.json"), &w).is_ok() {
            self.st.desk.last = w;
        }
    }
    pub fn save_spaces(&mut self) {
        let mut manual = self.st.desk.spaces.clone();
        manual[0] = Space::default();
        if store::save(&file("spaces.json"), &manual).is_err() {
            self.say("Could not save workspace", "Check the TBetter settings folder.");
        }
    }
    pub fn workspace(&mut self, n: u8, save: bool) {
        if n > 9 {
            return;
        }
        let slot = n as usize;
        if save {
            if n == 0 {
                return;
            }
            self.windows();
            let windows = self.capture();
            if windows.is_empty() {
                self.say("No visible apps", "Open some windows first.");
                return;
            }
            self.st.desk.spaces[slot].windows = windows;
            self.save_spaces();
            self.dirty |= crate::views::topic::VIEW;
            self.say("Workspace saved", &format!("Win + Alt + {n} restores these windows."));
            return;
        }
        let space = &self.st.desk.spaces[slot];
        if space.windows.is_empty() && space.pages.is_empty() {
            self.say("No saved workspace", "Right-click the dock and open Desktop tools.");
            return;
        }
        if self.st.cfg.general.tile_windows {
            self.say("Automatic tiling is on", "Press Ctrl + Alt + G before restoring a layout.");
            return;
        }
        let mut todo = space.windows.clone();
        todo.reverse();
        let pages: Vec<_> = space.pages.iter().filter(|x| valid_page(x)).take(8).cloned().collect();
        if !pages.is_empty() {
            util::thread("workspace pages", move || {
                for url in pages {
                    util::open(&url);
                }
            });
        }
        self.st.desk.quiet = space.quiet;
        self.st.desk.restore = Restore { todo, deadline: Some(Instant::now() + Duration::from_secs(20)), ..Default::default() };
        self.close(false);
        self.later(Tick::RestoreWorkspace, 0);
    }
    pub fn restore_step(&mut self) {
        let mut run = std::mem::take(&mut self.st.desk.restore);
        if run.deadline.is_none() {
            return;
        }
        if run.todo.is_empty() || run.deadline.is_some_and(|d| Instant::now() > d) {
            self.say("Workspace restored", &format!("{} placed, {} unavailable", run.used.len(), run.todo.len() + run.missed));
            return;
        }
        self.windows();
        let t = run.todo.pop().unwrap();
        let mut wait = 65;
        if let Some(w) = self.st.wins.iter().find(|w| !run.used.contains(&w.hwnd) && self.st.owner.get(&w.hwnd) == Some(&t.app)) {
            let screens = util::monitors();
            if let Some(m) = screens.iter().find(|s| s.name == t.screen).or_else(|| screens.iter().find(|s| s.primary)) {
                let r = target(m, t.at);
                if wins::pid(util::hwnd(w.hwnd)) == w.pid && wins::restore_frame(w.hwnd, m.id, r, t.max) {
                    run.used.push(w.hwnd)
                } else {
                    run.missed += 1
                }
            } else {
                run.missed += 1
            }
        } else if can_start(&self.st, &t.app) {
            if !run.asked.contains(&t.app) {
                let a = t.app.clone();
                run.asked.push(a.clone());
                util::thread("workspace", move || {
                    apps::launch(&a, false);
                });
                wait = 300;
            } else {
                wait = 220;
            }
            run.todo.insert(0, t);
        } else {
            run.missed += 1
        }
        self.st.desk.restore = run;
        self.later(Tick::RestoreWorkspace, wait);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remaps_to_portrait_and_clamps() {
        let m = util::Monitor { id: 1, name: "B".into(), x: -900, y: -200, w: 900, h: 1600, scale: 1., primary: true };
        assert_eq!(target(&m, [0.5, 0., 0.5, 1.]), rect(-450., -200., 450., 1600.));
        assert_eq!(target(&m, [1.2, -1., 1.1, 0.5]), rect(-900., -200., 900., 800.));
    }
}
