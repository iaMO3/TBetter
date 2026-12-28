//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 960.0;
pub const H: f32 = 690.0;
const NAV: f32 = 228.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Status => (g::CLOCK, tr("Clock and status")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let side = a.cut_left(NAV);
    ui.p.fill_gradient(side, 0., &[(0., c.accent.alpha(0.11)), (1., c.solid.alpha(0.15))], false);
    let mut nav = side.inset(13., 15.);
    let mut brand = nav.cut_top(54.).inset(9., 0.);
    mark(ui, brand.cut_left(27.).center(26., 26.));
    brand.cut_left(11.);
    ui.text(smooth_core::APP, brand, 16., 650, c.text);
    let group_h = if nav.h >= 505. { 32. } else { 0. };
    let step = ((nav.h - 3. * group_h) / Page::ALL.len() as f32).min(41.);
    for x in Page::ALL {
        if group_h > 0. {
            let section = match x {
                Page::General => Some(tr("Desktop")),
                Page::Search => Some(tr("Workspace")),
                Page::Privacy => Some(tr("System")),
                _ => None,
            };
            if let Some(group) = section {
                ui.text(&group.to_uppercase(), nav.cut_top(group_h).inset(12., 0.), 10.5, 600, c.faint);
            }
        }
        let r = nav.cut_top(step).inset(0., 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.p.fill(r, 11., c.accent.alpha(0.19));
            ui.p.fill(rect(r.x + 3., r.cy() - 8., 3., 16.), 1.5, c.accent);
        }
        ui.spot(r, name, 11., Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(14., 0.);
        ui.p.icon(gl, q.cut_left(18.), 15., if on { c.accent } else { c.dim });
        q.cut_left(12.);
        ui.text(name, q, 13., if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14., r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 18., 1., a.h - 36.), 0., c.line);
    let mut a = a.inset(27., 19.);
    let mut head = a.cut_top(51.);
    let (icon, name) = page(p);
    let badge = head.cut_left(39.).center(38., 38.);
    ui.p.fill(badge, 13., c.accent.alpha(0.16));
    ui.p.icon(icon, badge, 19., c.accent);
    head.cut_left(13.);
    ui.icon_button(head.cut_right(35.).center(34., 34.), g::CLOSE, tr("Close"), Act::Close);
    ui.text(name, head, 22., 650, c.text);
    a.cut_top(8.);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(7.);
        let r = self.a.cut_top(30.).inset(4., 0.);
        if !self.dry {
            let c = self.ui.c;
            self.ui.text(s, r, 13., 600, c.accent.mix(c.text, 0.36));
            let w = self.ui.p.measure(s, 13., 600) + 13.;
            if w < r.w { self.ui.p.fill(rect(r.x + w, r.cy(), r.w - w, 1.), 0., c.line); }
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        self.ui.p.stroke(r.inset(0.5, 0.5), ROW_RADIUS, 0.8, c.text.alpha(0.065));
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
    }
}

fn display_rows(l: &mut List) {
    let st = l.ui.st;
    let count = st.displays.len();
    if count == 0 { return; }
    let active = st.active_bars();
    l.section(&format!("{}  ·  {count}", tr("Connected displays")));
    for (i, d) in st.displays.iter().enumerate() {
        let m = &d.monitor;
        let mut opts = d.options(&st.cfg.bar);
        if active == 0 && i == 0 { opts.show = true; }
        let number = m.name.rsplit("DISPLAY").next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(i + 1);
        let mut title = format!("{} {number}", tr("Display"));
        let location = if m.primary { tr("Primary") } else if m.x + m.w <= 0 { tr("Left") }
            else if m.x > 0 { tr("Right") } else if m.y < 0 { tr("Above") } else { tr("Below") };
        title.push_str(&format!("  ·  {location}"));
        let mut sub = format!("{} × {}", m.w, m.h);
        if !d.model.is_empty() && !d.model.starts_with("Generic") && d.model.len() < 19 {
            sub.push_str(&format!("  ·  {}", d.model));
        }
        let set = |next: DisplayBar| -> Change {
            let key = d.key.clone();
            Rc::new(move |c| { c.bar.displays.insert(key.clone(), next); })
        };
        let mut modes: Vec<Pick> = vec![];
        if !opts.show || active > 1 {
            modes.push((tr("Off"), !opts.show, set(DisplayBar { show: false, ..opts })));
        }
        for (label, hide) in [(tr("Show"), Hide::Never), (tr("Auto"), Hide::Always), (tr("Smart"), Hide::Covered)] {
            modes.push((label, opts.show && opts.hide == hide, set(DisplayBar { show: true, hide, ..opts })));
        }
        let edge: [Pick; 2] = [
            (tr("Bottom"), opts.edge == Edge::Bottom, set(DisplayBar { edge: Edge::Bottom, ..opts })),
            (tr("Top"), opts.edge == Edge::Top, set(DisplayBar { edge: Edge::Top, ..opts })),
        ];
        if l.a.w < 590. {
            l.pick(&title, &sub, &modes);
            if opts.show { l.pick(tr("Place on the screen"), "", &edge); }
            continue;
        }
        let width = 65. * modes.len() as f32;
        if let Some(mut row) = l.row(&title, &sub, width + if opts.show { 145. } else { 0. }) {
            let mut choices = |r: Rect, v: &[Pick]| {
                let items: Vec<_> = v.iter().map(|(label, on, f)| (label.to_string(), *on, Act::Set(f.clone()))).collect();
                let start = l.ui.out.spots.len();
                l.ui.segments(r.center(r.w, 34.), &items);
                for spot in &mut l.ui.out.spots[start..] { spot.detail = title.clone(); }
            };
            if opts.show {
                choices(row.cut_right(135.), &edge);
                row.cut_right(10.);
            }
            choices(row.cut_right(width), &modes);
        }
    }
    l.note(tr("Show keeps the bar visible. Auto reveals it at the edge. Smart hides it when a window overlaps. Off removes it from that display."));
    l.note(tr("A full-screen game hides the bar only on its own display. Keep at least one bar enabled."));
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "English" => Lang::En, "Polski" => Lang::Pl));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Limit idle memory"), tr("Limits resident memory. May increase paging."), cfg.general.limit_ram, |c| c.general.limit_ram ^= true);
            if cfg.general.limit_ram {
                use smooth_core::config::IdleBudget::*;
                let budget = cfg.general.idle_budget();
                l.pick(tr("Idle memory budget"), tr("Choose 16 MB to reduce paging during playback."), &[
                    ("10 MB", budget == Small, Rc::new(|c| c.general.set_idle_budget(Small))),
                    ("12 MB", budget == Compact, Rc::new(|c| c.general.set_idle_budget(Compact))),
                    ("16 MB", budget == Roomy, Rc::new(|c| c.general.set_idle_budget(Roomy))),
                ]);
            }
            l.toggle(tr("Tile windows"), tr("Drag a title bar to swap tiles. Resize an edge to move the divider."), cfg.general.tile_windows, |c| c.general.tile_windows ^= true);
            l.toggle(tr("Accent cursors"), tr("Use Smooth Enhanced pointers across the desktop"), cfg.general.accent_cursors, |c| c.general.accent_cursors ^= true);
            l.toggle(tr("Step aside for games"), tr("Keeps the game display clear and releases keyboard shortcuts"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            if let Some(q) = l.row(tr("Dock edge glow"), tr("Set to 0% to remove the outline"), 220.) {
                let glow = cfg.look.dock_glow;
                let r = rect(q.right() - 198., q.cy() - 14., 132., 28.);
                l.ui.slider(r, glow as f32 / 100., None, tr("Dock edge glow"), Slide::DockGlow);
                l.ui.right(&format!("{}%", glow), rect(q.right() - 58., q.y, 58., q.h), 12.5, 400, l.ui.c.text);
            }
            l.toggle(tr("Glass menus"), tr("Use live glass for classic Windows menus and submenus"), cfg.look.classic_menus, |c| c.look.classic_menus ^= true);
            if cfg.look.classic_menus {
                let opacity = cfg.look.menu_opacity;
                if let Some(q) = l.row(tr("Menu opacity"), tr("Increase for stronger contrast"), 220.) {
                    let r = rect(q.right() - 198., q.cy() - 14., 132., 28.);
                    l.ui.slider(r, (opacity as f32 - 60.) / 40., None, tr("Menu opacity"), Slide::MenuOpacity);
                    l.ui.right(&format!("{}%", opacity), rect(q.right() - 58., q.y, 58., q.h), 12.5, 400, l.ui.c.text);
                }
                if let Some(q) = l.row(tr("Menu corner radius"), "", 282.) {
                    let radius = cfg.look.menu_radius;
                    let preview = rect(q.right() - 274., q.cy() - 18., 52., 36.);
                    let c = l.ui.c;
                    l.ui.p.fill(preview, radius, c.accent.alpha(0.78));
                    l.ui.p.fill(preview, radius, c.solid.alpha(opacity as f32 / 100.));
                    l.ui.p.stroke(preview, radius, 1., c.rim);
                    for i in 0..3 {
                        l.ui.p.fill(rect(preview.x + 11., preview.y + 10. + i as f32 * 7., [25., 30., 20.][i], 2.), 1., c.text.alpha(0.72));
                    }
                    let r = rect(q.right() - 198., q.cy() - 14., 132., 28.);
                    l.ui.slider(r, radius / 18., None, tr("Menu corner radius"), Slide::MenuRadius);
                    l.ui.right(&format!("{} px", radius as u32), rect(q.right() - 58., q.y, 58., q.h), 12.5, 400, c.text);
                }
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.button("Desktop features", "Tools, integrations and background activity", "Manage", Act::Open(What::Desk(crate::desk::Tool::Features)));
            l.button("Panel designs", "61 finishes and individual panel overrides", "Browse", Act::Open(What::Desk(crate::desk::Tool::Looks)));
            l.button("Alt+Tab layout", "Choose a switcher", "Choose", Act::Open(What::Desk(crate::desk::Tool::Looks)));
            l.toggle("Disable motion", "Show panels immediately", cfg.look.no_animation, |c|c.look.no_animation ^= true);
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Status => {
            let s = &cfg.bar.status;
            let preview = l.a.cut_top(67.).inset(0., 2.);
            if !l.dry {
                let ui = &mut l.ui;
                let ctx = ui.ctx;
                let w = super::bar::size(st, ui.p.shared(), ctx, Island::Status).0;
                ui.p.fill_gradient(preview, 16., &[(0., ui.c.accent.alpha(0.17)), (1., ui.c.card)], true);
                if w > 0. && w < preview.w - 8. {
                    let bounds = preview.center(w, super::bar::H);
                    let radius = cfg.bar.corner_radius.min(20.);
                    ui.p.fill(bounds, radius, ui.c.solid.alpha(0.72));
                    ui.p.stroke(bounds, radius, 1., ui.c.accent.alpha(0.65));
                    ui.p.inner(bounds, |p| super::bar::draw(&mut Ui::new(p, st, ctx), Island::Status));
                } else {
                    ui.center(tr("No status items visible"), preview, 13., 500, ui.c.dim);
                }
            }
            type Switch = (&'static str, bool, fn(&mut Config));
            let pair = |l: &mut List, left: Switch, right: Switch| {
                let row = l.a.cut_top(51.).inset(0., 3.);
                if l.dry { return; }
                let w = (row.w - 8.) / 2.;
                for (x, (label, on, f)) in [(row.x, left), (row.x + w + 8., right)] {
                    let r = rect(x, row.y, w, row.h);
                    let c = l.ui.c;
                    l.ui.p.fill(r, ROW_RADIUS, c.card);
                    l.ui.text(label, rect(x + 14., r.y, w - 82., r.h), 13., 400, c.text);
                    l.ui.toggle(r, 14., ROW_RADIUS, on, label, Act::Set(Rc::new(f)));
                }
            };
            l.section(tr("Quick settings"));
            pair(l, (tr("Tray arrow"), s.background, |c| c.bar.status.background ^= true), ("Bluetooth", s.bluetooth, |c| c.bar.status.bluetooth ^= true));
            pair(l, (tr("Network"), s.network, |c| c.bar.status.network ^= true), (tr("Volume"), s.volume, |c| c.bar.status.volume ^= true));
            pair(l, (tr("Battery"), s.battery, |c| c.bar.status.battery ^= true), (tr("Weather"), s.weather, |c| c.bar.status.weather ^= true));
            l.section(tr("Date and time"));
            pair(l, (tr("Weekday"), s.weekday, |c| c.bar.status.weekday ^= true), (tr("Day of month"), s.date, |c| c.bar.status.date ^= true));
            pair(l, (tr("Clock"), s.clock, |c| c.bar.status.clock ^= true), (tr("Notification bell"), s.bell, |c| c.bar.status.bell ^= true));
            l.section(tr("Privacy indicators"));
            pair(l, (tr("Microphone"), s.microphone, |c| c.bar.status.microphone ^= true), (tr("Camera"), s.camera, |c| c.bar.status.camera ^= true));
            l.button(tr("All screens"), tr("Items appear when available."), tr("Show all"), Act::Set(Rc::new(|c| c.bar.status = Default::default())));
        }
        Page::Bar => {
            display_rows(l);
            l.section(tr("Position"));
            if let Some(q) = l.row(tr("Bar corner radius"), "", 250.0) {
                let radius = cfg.bar.corner_radius;
                let slider = rect(q.right() - 198., q.cy() - 14., 132., 28.);
                l.ui.slider(slider, radius / 23., None, tr("Bar corner radius"), Slide::BarRadius);
                l.ui.right(&format!("{} px", radius as u32), rect(q.right() - 58., q.y, 58., q.h), 12.5, 400, l.ui.c.text);
            }
            if st.active_bars() > 1 {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            if st.displays.iter().any(|d| {
                let bar = d.options(&cfg.bar);
                bar.show && bar.hide == Hide::Never
            }) {
                l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
                if !cfg.bar.reserve_space {
                    l.toggle(tr("Keep space on portrait screens"), "", cfg.bar.reserve_portrait, |c| c.bar.reserve_portrait ^= true);
                }
            }
            l.section(tr("New displays"));
            l.toggle(tr("Show on new displays"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            l.pick(tr("Default position"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.pick(tr("Default auto-hide"), "", picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always));
            l.note(tr("Defaults also apply to displays you have not customized."));
            if !cfg.bar.displays.is_empty() {
                l.button(tr("Use defaults on all displays"), "", tr("Reset"), Act::Set(Rc::new(|c| c.bar.displays.clear())));
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.toggle("Copy detected codes automatically", "Replaces the clipboard when a login code arrives", cfg.alerts.copy_codes, |c| {c.alerts.copy_codes ^= true; if c.alerts.copy_codes {c.alerts.codes=true;}});
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            let claude_on = cfg.ai.accounts.get("claude") == Some(&Seat::Bar);
            let cards = l.a.cut_top(110.).inset(0., 3.);
            if !l.dry {
                let w = (cards.w - 10.) / 2.;
                let ui = &mut l.ui;
                let c = ui.c;
                for (i, (name, id)) in [("Codex", "codex"), ("Claude", "claude")].into_iter().enumerate() {
                    let r = rect(cards.x + i as f32 * (w + 10.), cards.y, w, cards.h);
                    let tint = if i == 0 { c.accent } else { smooth_core::color::rgb(0xf18153) };
                    ui.p.fill_gradient(r, 16., &[(0., tint.alpha(0.16)), (1., c.card)], true);
                    ui.p.stroke(r.inset(0.5,0.5), 16., 1., tint.alpha(0.3));
                    let icon = rect(r.x+16., r.y+15., 27., 27.);
                    if i == 0 { ui.picture(&IconRef::App(super::bar::CHATGPT.into()), icon); }
                    else { super::bar::claude_mark(ui, icon); }
                    ui.text(name, rect(r.x+54., r.y+13., w-64., 30.), 16., 600, c.text);
                    let used = st.accounts.iter().find(|p| p.id == id).and_then(|p| p.main(cfg.ai.number, utc(st)));
                    let caption = used.as_ref().map_or_else(|| tr("Usage unavailable").to_string(), |v| limit(&cfg.ai, v.used));
                    if i == 0 {
                        ui.text(&caption, rect(r.x+16., r.y+48., w-32., 25.), 14., 500, c.text);
                        let rail = rect(r.x+16., r.bottom()-21., w-32., 5.);
                        ui.p.fill(rail, 2.5, c.track);
                        if let Some(v) = used {
                            ui.p.fill(rect(rail.x, rail.y, rail.w * cfg.ai.shown(v.used/100.).clamp(0.,1.), 5.), 2.5, tint);
                        }
                    } else {
                        ui.text(&caption, rect(r.x+16., r.y+56., w-145., 32.), 12.5, 500, c.dim);
                        ui.button(rect(r.right()-124., r.y+56., 110., 32.), None, tr("Open Claude"), Kind::Normal, Act::Launch(super::bar::CLAUDE.into()));
                    }
                }
            }
            l.section(tr("On the bar"));
            l.toggle("Codex", tr("Refresh when local usage changes"), cfg.ai.codex && cfg.ai.accounts.get("codex").is_none_or(|s| *s == Seat::Bar), |c| {
                c.ai.codex = !c.ai.codex || c.ai.accounts.get("codex").is_some_and(|s| *s != Seat::Bar);
                c.ai.accounts.insert("codex".into(), if c.ai.codex { Seat::Bar } else { Seat::Hidden });
            });
            l.toggle(tr("Claude meter"), tr("Only visible when Claude reports a percentage"), claude_on, |c| {
                let on = c.ai.accounts.get("claude") == Some(&Seat::Bar);
                c.ai.accounts.insert("claude".into(), if on { Seat::Hidden } else { Seat::Bar });
            });
            l.toggle(tr("Follow the active AI"), tr("Switch the logo and usage on every screen when you change apps or tabs."), cfg.ai.follow_active, |c| c.ai.follow_active ^= true);
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }

            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                    if let Some(q) = l.row(tr("Ring logo"), "", 310.0) {
                        use super::bar::{CHATGPT, CLAUDE};
                        let key = format!("ai:{}", p.id);
                        let chosen = cfg.bar.icons.get(&key).map(String::as_str);
                        let mut x = q.right() - 310.0;
                        for (label, id, width) in [(tr("Auto"), "", 57.), ("ChatGPT", CHATGPT, 84.), ("Claude", CLAUDE, 70.), (tr("Custom…"), "*", 84.)] {
                            let active = match id {
                                "*" => !matches!(chosen, None | Some(CHATGPT) | Some(CLAUDE)),
                                _ => chosen.unwrap_or("") == id,
                            };
                            let k = key.clone();
                            let action = match id {
                                "" => Act::ResetIcon(k),
                                "*" => Act::ChooseIcon(k),
                                _ => Act::Set(Rc::new(move |c| { c.bar.icons.insert(k.clone(), id.into()); })),
                            };
                            l.ui.button(rect(x, q.cy() - 16., width, 32.), None, label, if active { Kind::Primary } else { Kind::Normal }, action);
                            x += width + 5.;
                        }
                    }
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth Enhanced {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle("Install updates when idle", "Check release size and checksum, then restart after 90 seconds idle",cfg.general.auto_install,|c|{c.general.auto_install^=true;if c.general.auto_install{c.general.updates=true;}});
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(smooth_core::color::system_accent);
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
