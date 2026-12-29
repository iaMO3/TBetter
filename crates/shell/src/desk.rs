//! Native desktop tools. Slow integrations run only on request.
use crate::{
    app::{file, App, Tick},
    connections::{self as net, Request, Response},
    state::*,
    ui::{g, Kind, Ui},
    views::topic,
    workspaces::{Place, Restore, Space},
};
use smooth_core::{
    calc,
    color::{Color, Palette},
    edit::TextBox,
    store, Rect,
};
use smooth_platform::{audio, util};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Hub,
    Spaces,
    Notes,
    Calc,
    Agenda,
    Transfers,
    Mail,
    Phone,
    Calls,
    Looks,
    Keys,
    Lyrics,
    Features,
}
use Tool::*;
pub const TOOLS: &[Tool] = &[Hub, Spaces, Notes, Calc, Agenda, Transfers, Mail, Phone, Calls, Looks, Keys, Lyrics, Features];
impl Tool {
    pub fn enabled(self, st: &State) -> bool {
        matches!(self, Hub | Features) || st.cfg.general.hidden_tools.is_empty() || !st.cfg.general.hidden_tools.iter().any(|t| t == self.name())
    }
    pub fn name(self) -> &'static str {
        match self {
            Hub => "Desktop tools",
            Spaces => "Workspaces",
            Notes => "Notebooks",
            Calc => "Calculator tape",
            Agenda => "Free time",
            Transfers => "Downloads",
            Mail => "Mail",
            Phone => "Phone",
            Calls => "Call controls",
            Looks => "Design gallery",
            Keys => "Keyboard shortcuts",
            Lyrics => "Lyrics",
            Features => "Features",
        }
    }
}
#[derive(Clone)]
pub enum Action {
    Slot(u8, bool),
    Silence(usize),
    Record,
    Quiet,
    Page(usize),
    Rename(usize),
    Scope,
    Design(i32),
    Accent(String),
    Layout(u8),
    QuickText(&'static str),
    Visible(Tool),
    Online,
    AutoUpdate,
    AutoCodes,
    Menus,
    WatchDownloads,
    Photo,
    RemovePhoto,
    Write,
    Autosave,
    Bind,
    Edit(usize),
    Check(usize),
    New,
    Key(String),
    Recall(usize),
    Clear,
    Fetch(Request),
    Forget,
    Mic,
    Input(String),
    Refresh,
}
use Action::*;
#[derive(Default)]
pub struct Data {
    pub spaces: Vec<Space>,
    pub quiet: bool,
    pub last: Vec<Place>,
    pub restore: Restore,
    pub notes: Vec<(PathBuf, String)>,
    editing: Option<usize>,
    pub changed: bool,
    name_slot: Option<usize>,
    pub tape: Vec<(String, String)>,
    scope: usize,
    pub page: usize,
    pub info: String,
    pub response: Response,
    pub ring: Response,
    ring_busy: bool,
    pub photo: Option<std::rc::Rc<smooth_compose::Bitmap>>,
    pub pending_photo: Option<String>,
    pub generation: u64,
    pub busy: bool,
    minute: i64,
    pub lyrics: Vec<(f64, String)>,
    song: String,
}
impl Data {
    pub fn load(&mut self) {
        self.spaces = store::load(&file("spaces.json"));
        self.spaces.resize(10, Space::default());
        self.spaces[0] = Space { windows: store::load(&file("session.json")), name: "Previous session".into(), ..Default::default() };
        self.tape = store::load(&file("calculator.json"));
        self.tape.truncate(40);
    }
    fn read_notes(&mut self) {
        self.notes.clear();
        self.editing = None;
        let dir = file("Notebooks");
        let _ = fs::create_dir_all(&dir);
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_file()) && e.path().extension().is_some_and(|x| x == "txt") && e.metadata().is_ok_and(|m| m.len() < 262144) {
                if let Ok(s) = fs::read_to_string(e.path()) {
                    self.notes.push((e.path(), s));
                }
            }
        }
        self.notes.sort_by(|a, b| b.0.cmp(&a.0));
    }
}
const SCOPES: [&str; 9] = ["Every panel", "Dock", "Home", "Start", "Controls", "Switcher", "Menus", "Settings", "Tools"];
pub fn palette(st: &State, w: &What) -> Palette {
    let index = match w {
        What::Island(_) => 1,
        What::Home => 2,
        What::Start => 3,
        What::Quick(_) => 4,
        What::Switcher => 5,
        What::Menu(_) => 6,
        What::Settings(_) => 7,
        What::Desk(_) => 8,
        _ => 0,
    };
    let cfg = &st.cfg.look;
    let id = cfg.panel_designs.get(SCOPES[index]).copied().unwrap_or(cfg.design);
    let mut p = st.pal;
    if id > 0 {
        let hue = 185. + ((id - 1) % 12) as f32 * 30.;
        let strength = (id - 1) / 12;
        let sat = 0.26 + strength as f32 * 0.11;
        let light = if p.dark { 0.12 + 0.032 * strength as f32 } else { 0.92 - 0.021 * strength as f32 };
        let top = Color::from_hsl(hue, sat, light);
        let bottom = Color::from_hsl(hue + 14. + strength as f32 * 13., sat, light * 0.84);
        p.tint = (top.alpha(p.tint.0.a), bottom.alpha(p.tint.1.a));
        let rim = Color::from_hsl(hue, 0.9, 0.84);
        p.rim = (rim.alpha(0.8), rim.alpha(0.3));
        p.solid = top;
    }
    p
}
const LAYOUTS: [&str; 6] = ["Grid", "Carousel", "Ribbon", "List", "Map", "Icons"];
pub fn button(ui: &mut Ui, r: Rect, t: &str, a: Action) {
    ui.button(r.inset(3., 3.), None, t, Kind::Normal, Act::Desk(a));
}
fn go(ui: &mut Ui, r: Rect, t: &str, w: What) {
    ui.button(r.inset(3., 3.), None, t, Kind::Normal, Act::Open(w));
}
pub fn field(ui: &mut Ui, r: Rect, id: u8, label: &str) {
    ui.field(r.inset(3., 3.), Field::Desk(id), label, None, 14.);
}
pub fn text(ui: &Ui, r: Rect, t: &str) {
    ui.text(t, r.inset(6., 0.), 13., 400, ui.c.dim);
}
pub fn pager(ui: &mut Ui, mut row: Rect, n: usize, per: usize) -> usize {
    let page = ui.st.desk.page.min(n.saturating_sub(1) / per);
    if n > per {
        button(ui, row.cut_left(95.), "Previous", Page(page.saturating_sub(1)));
        button(ui, row.cut_right(95.), "Next", Page((page + 1).min(n.saturating_sub(1) / per)));
        ui.center(&format!("{} / {}", page + 1, n.div_ceil(per)), row, 13., 500, ui.c.dim);
    }
    page * per
}
fn clock(t: i64) -> String {
    let m = smooth_core::date::minutes(t);
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn free(mut spans: Vec<(i64, i64)>, base: i64) -> Vec<String> {
    spans.sort();
    let mut start = base + 8 * 3600;
    let end = base + 20 * 3600;
    let mut out = vec![];
    for (a, b) in spans.into_iter().chain([(end, end)]) {
        if b < start || a > end {
            continue;
        }
        if a - start >= 900 {
            out.push(format!("{} – {}     ·     {} min", clock(start), clock(a), (a - start) / 60));
        }
        start = start.max(b);
    }
    out
}
fn agenda(ui: &mut Ui, mut a: Rect) {
    use smooth_core::{
        date::Date,
        i18n::{month, weekday_short},
    };
    let (st, c) = (ui.st, ui.c);
    let day = st.day;
    let base = day.at(0);
    let mut bottom = a.cut_bottom(50.);
    ui.button(bottom.cut_right(95.).inset(3., 3.), None, "Add", Kind::Primary, Act::Submit(Field::Agenda));
    ui.field(bottom.inset(3., 3.), Field::Agenda, "Alarm 07:30 · Monthly rent tomorrow 15:00", None, 14.);
    let mut cal = a.cut_left(a.w * 0.49).inset(2., 0.);
    let mut nav = cal.cut_top(43.);
    for (step, label) in [(-1, "‹"), (1, "›")] {
        let r = if step < 0 { nav.cut_left(45.) } else { nav.cut_right(45.) };
        ui.button(r.inset(2., 2.), None, label, Kind::Normal, Act::Day(day.add_months(step)));
    }
    ui.center(&format!("{} {}", month(day.m), day.y), nav, 16., 600, c.text);
    let first = Date::new(day.y, day.m, 1).week_start(st.week);
    let w = cal.w / 7.;
    let mut labels = cal.cut_top(32.);
    for k in 0..7 {
        ui.center(weekday_short(first.add(k).weekday()), labels.cut_left(w), 11., 500, c.dim);
    }
    let h = (cal.h - 64.) / 6.;
    for week in 0..6 {
        let mut row = cal.cut_top(h);
        for j in 0..7 {
            let d = first.add(week * 7 + j);
            let r = row.cut_left(w).inset(2., 2.);
            let picked = d == day;
            if picked {
                ui.p.fill(r, 10., c.accent);
            }
            let ink = if picked {
                Color::BLACK
            } else if d.m == day.m {
                c.text
            } else {
                c.faint
            };
            ui.center(&d.d.to_string(), r, 13., 500, ink);
            if st.own.iter().any(|v| Date::of(v.start) == d) || st.events.iter().any(|v| v.start < d.add(1).at(0) && v.end > d.at(0)) {
                ui.p.circle(r.cx(), r.bottom() - 5., 1.8, if picked { ink } else { c.accent });
            }
            ui.spot(r, &d.key(), 10., Act::Day(d));
        }
    }
    let mut row = cal.cut_top(49.);
    ui.button(row.cut_left(row.w / 2.).inset(3., 3.), None, "Today", Kind::Normal, Act::Day(st.today()));
    go(ui, row, "Timers", What::Home);
    a.cut_left(12.);
    ui.text(&format!("{} {} {}", weekday_short(day.weekday()), day.d, month(day.m)), a.cut_top(43.).inset(6., 0.), 17., 600, c.text);
    let events = st.agenda(day);
    let windows = events.iter().map(|(start, end, _, _, id, _)| (*start, if id.is_some() { *start + 1800 } else { *end })).collect();
    let gaps = free(windows, base);
    let mut rows: Vec<_> = events.into_iter().map(|(at, _, name, _, id, _)| (at, format!("{}   {name}", clock(at)), id, false)).collect();
    for line in gaps {
        let m = line.get(..5).and_then(|s| s.split_once(':')).and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)).unwrap_or(0);
        rows.push((day.at(m), format!("Free   {line}"), None, true));
    }
    for todo in st.todos.iter().filter(|t| !t.done && t.day == day) {
        rows.push((base, format!("□   {}", todo.text), None, false));
    }
    rows.sort_by_key(|row| row.0);
    let per = ((a.h - 40.) / 45.).floor().max(1.) as usize;
    let off = pager(ui, a.cut_bottom(40.), rows.len(), per);
    for (_, s, id, gap) in rows.iter().skip(off).take(per) {
        let mut r = a.cut_top(45.).inset(3., 3.);
        ui.p.fill(r, 10., c.card);
        if let Some(i) = id {
            ui.icon_button(r.cut_right(31.).center(24., 24.), g::CLOSE, "Delete", Act::EventDelete(*i));
        }
        ui.text(s, r.inset(8., 0.), 13., 500, if *gap { c.good } else { c.text });
    }
}
pub fn draw(ui: &mut Ui, t: Tool) {
    let mut a = ui.p.area().inset(20., 18.);
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    let mut head = a.cut_top(47.);
    ui.button(head.cut_right(75.).inset(2., 4.), None, "Close", Kind::Quiet, Act::Close);
    if t == Hub {
        go(ui, head.cut_right(128.), "Features", What::Desk(Features));
    }
    if t != Hub {
        go(ui, head.cut_left(85.), "‹ Tools", What::Desk(Hub));
    }
    ui.text(t.name(), head.inset(8., 0.), 21., 600, c.text);
    let foot = a.cut_bottom(32.);
    text(ui, foot, if d.busy { "Working…" } else { &d.info });
    a.cut_top(8.);
    match t {
        Hub => {
            let h = ((a.h - 78.) / 3.).min(124.);
            let visible: Vec<_> = TOOLS[1..10].iter().copied().filter(|t| t.enabled(st)).collect();
            for row in visible.chunks(3) {
                let mut part = a.cut_top(h);
                let w = part.w / 3.;
                for &tool in row {
                    let r = part.cut_left(w).inset(4., 4.);
                    ui.p.fill(r, 16., c.card);
                    let glyph = match tool {
                        Spaces => g::APPS,
                        Notes => g::EDIT,
                        Calc => g::CALC,
                        Agenda => g::CLOCK,
                        Transfers => g::DOWNLOAD,
                        Mail => g::GLOBE,
                        Phone => g::GLOBE,
                        Calls => g::MIC,
                        _ => g::BRUSH,
                    };
                    ui.p.icon(glyph, r.center(33., 33.).offset(0., -14.), 23., c.accent);
                    ui.center(tool.name(), r.center(r.w - 4., 22.).offset(0., 19.), 14., 600, c.text);
                    ui.spot(r, tool.name(), 16., Act::Open(What::Desk(tool)));
                }
            }
            let mut row = a.cut_top(50.);
            go(ui, row.cut_left(row.w / 3.), "Calendar and timers", What::Home);
            go(ui, row.cut_right(row.w / 2.), "Shortcuts · F1", What::Desk(Keys));
            go(ui, row, "Audio mixer", What::Quick(Quick::Sound));
        }
        Features => {
            let g = &st.cfg.general;
            let flags = [
                ("Download ring on dock", g.download_ring, WatchDownloads),
                ("Automatic updates when idle", g.auto_install, AutoUpdate),
                ("Online lyrics via LRCLIB", g.lyric_lookup, Online),
                ("Copy login codes", st.cfg.alerts.copy_codes, AutoCodes),
                ("Remember session", g.remember_session, Record),
                ("Classic menu glass", st.cfg.look.classic_menus, Menus),
            ];
            text(ui, a.cut_top(30.), "Show tools on the dock and in Start");
            for chunk in TOOLS[1..12].chunks(3) {
                let mut row = a.cut_top(47.);
                let width = row.w / 3.;
                for &tool in chunk {
                    ui.toggle(row.cut_left(width).inset(3., 2.), 9., 11., tool.enabled(st), tool.name(), Act::Desk(Visible(tool)));
                }
            }
            text(ui, a.cut_top(34.), "Optional features · Online lyrics shares track details when you open Lyrics");
            for chunk in flags.chunks(2) {
                let mut row = a.cut_top(49.);
                let width = row.w / 2.;
                for (name, on, action) in chunk {
                    ui.toggle(row.cut_left(width).inset(3., 2.), 10., 11., *on, name, Act::Desk(action.clone()));
                }
            }
            go(ui, a.cut_top(42.), "More settings", What::Settings(crate::state::Page::General));
        }
        Keys => {
            text(ui, a.cut_top(36.), "Win + Alt, then the letter for Notes, Timer, Calendar, Reminders or Calculator");
            let mut row = a.cut_top(50.);
            button(ui, row.cut_right(95.), "Apply", Bind);
            field(ui, row, 10, "Five different letters · NTDMC by default · clear to disable");
            for line in [
                "Win + Alt + 1–9     Restore a workspace",
                "Win + Alt + Shift + 1–9     Save a workspace",
                "Win + Alt + 0     Restore the previous session",
                "Ctrl + Alt + G     Toggle tiling",
                "Ctrl + Alt + J / L     Swap / change layout",
                "Alt + Tab     Switch windows · Type to filter",
                "Tab / Shift + Tab     Move focus · Enter selects · Esc closes",
                "F1     Show shortcuts",
            ] {
                text(ui, a.cut_top(40.), line);
            }
        }
        Lyrics => {
            let name = lyric_name(st);
            let mut row = a.cut_top(46.);
            ui.button(row.cut_right(100.).inset(3., 3.), None, "Folder", Kind::Normal, Act::Url(file("Lyrics").to_string_lossy().into_owned()));
            button(ui, row.cut_right(110.), "Reload", Refresh);
            text(ui, row, &name);
            let mut row = a.cut_top(42.);
            button(ui, row.cut_left(149.), if st.cfg.general.lyric_lookup { "Online · On" } else { "Online · Off" }, Online);
            text(ui, row, "When enabled, shares title and artist with LRCLIB.");
            if d.lyrics.is_empty() || name != d.song {
                text(ui, a.cut_top(40.), "Save a timed LRC file with the name above in Lyrics, then reload.");
                if name.is_empty() {
                    text(ui, a.cut_top(40.), "Play a track first.")
                }
            } else {
                let time = st.track.as_ref().map_or(0., |t| t.now());
                let n = d.lyrics.partition_point(|v| v.0 <= time);
                for (i, (_, line)) in d.lyrics.iter().enumerate().skip(n.saturating_sub(4)).take(7) {
                    let on = i + 1 == n;
                    ui.center(line, a.cut_top(46.), if on { 19. } else { 15. }, 500, if on { c.accent } else { c.dim });
                }
            }
            go(ui, a.cut_bottom(44.), "Playback controls", What::Home);
        }
        Spaces => {
            let mut row = a.cut_top(41.);
            button(ui, row.cut_left(row.w * 0.55), if st.cfg.general.remember_session { "Remember session · On" } else { "Remember session · Off" }, Record);
            button(ui, row, if d.quiet { "Resume notifications" } else { "Silence notifications" }, Quiet);
            text(ui, a.cut_top(30.), "Win + Alt + 1–9 restores · Add Shift to save visible windows · 0 restores last session");
            let h = ((a.h - 42.) / 10.).min(39.);
            for (i, space) in d.spaces.iter().enumerate() {
                let mut row = a.cut_top(h);
                let count = space.windows.len() + space.pages.len();
                if count > 0 {
                    button(ui, row.cut_right(93.), "Restore", Slot(i as u8, false));
                } else {
                    row.cut_right(93.);
                }
                if i > 0 {
                    button(ui, row.cut_right(91.), if count > 0 { "Replace" } else { "Save" }, Slot(i as u8, true));
                    button(ui, row.cut_right(94.), if space.quiet { "Silent" } else { "Alerts" }, Silence(i));
                }
                let name = if space.name.is_empty() { format!("Workspace {i}") } else { space.name.clone() };
                if i > 0 {
                    button(ui, row, &format!("{i}    {name}   ·   {count}"), Rename(i));
                } else {
                    text(ui, row, &format!("0    {name}   ·   {count} windows"));
                }
            }
            if let Some(i) = d.name_slot {
                let mut row = a.cut_top(42.);
                field(ui, row.cut_left(row.w * 0.33), 3, &format!("Name for slot {i}"));
                field(ui, row, 11, "HTTPS links separated by spaces · Enter saves");
            }
        }
        Calc => {
            let mut row = a.cut_top(52.);
            button(ui, row.cut_right(82.), "Clear", Clear);
            field(ui, row, 1, "Type a calculation, then press Enter");
            let mut body = a;
            let mut pad = body.cut_left(body.w * 0.54);
            let h = (pad.h / 6.).min(66.);
            for line in [["(", ")", "%", "⌫"], ["7", "8", "9", "/"], ["4", "5", "6", "*"], ["1", "2", "3", "-"], ["0", ".", "=", "+"]] {
                let mut row = pad.cut_top(h);
                let w = row.w / 4.;
                for k in line {
                    button(ui, row.cut_left(w), k, Key(k.into()));
                }
            }
            let comma = smooth_platform::util::decimal_comma();
            let v = calc::eval(st.draft(Field::Desk(1)), comma, smooth_platform::util::thousand_points()).map(|v| calc::show(v, comma)).unwrap_or_default();
            ui.right(&v, pad.cut_top(48.).inset(10., 0.), 22., 600, c.accent);
            text(ui, body.cut_top(26.), "Recent results · select to reuse");
            let per = ((body.h - 47.) / 46.).floor().max(1.) as usize;
            let off = pager(ui, body.cut_bottom(41.), d.tape.len(), per);
            for (i, (expr, ans)) in d.tape.iter().enumerate().skip(off).take(per) {
                button(ui, body.cut_top(46.), &format!("{expr} = {ans}"), Recall(i));
            }
        }
        Notes => {
            let mut top = a.cut_top(46.);
            ui.button(top.cut_right(98.).inset(3., 3.), None, "Files", Kind::Normal, Act::Url(file("Notebooks").to_string_lossy().into_owned()));
            button(ui, top.cut_right(98.), "New", New);
            field(ui, top, 0, "Search all notebooks");
            let mut row = a.cut_top(48.);
            field(ui, row.cut_left(row.w * 0.27), 4, "Notebook");
            button(ui, row.cut_right(89.), if d.editing.is_some() { "Update" } else { "Add" }, Write);
            field(ui, row, 2, "Note or checklist item");
            text(ui, a.cut_top(31.), "Autosaves locally · Start a line with # for a heading · Enter finishes");
            let q = st.draft(Field::Desk(0)).to_lowercase();
            let notes: Vec<_> = d.notes.iter().enumerate().filter(|(_, (_, s))| s.to_lowercase().contains(&q)).collect();
            let per = ((a.h - 45.) / 44.).floor().max(1.) as usize;
            let off = pager(ui, a.cut_bottom(42.), notes.len(), per);
            for (i, (_, s)) in notes.into_iter().skip(off).take(per) {
                let mut row = a.cut_top(44.);
                if let Some((_, heading)) = s.split_once(" · # ") {
                    ui.text(heading, row.inset(10., 0.), 17., 600, c.accent);
                    ui.spot(row, heading, 10., Act::Desk(Edit(i)));
                    continue;
                }
                button(ui, row.cut_left(50.), if s.starts_with("[x]") { "✓" } else { "□" }, Check(i));
                button(ui, row, s.get(4..).filter(|_| s.starts_with("[x] ") || s.starts_with("[ ] ")).unwrap_or(s), Edit(i));
            }
        }
        Agenda => agenda(ui, a),
        Looks => {
            let l = &st.cfg.look;
            let key = SCOPES[d.scope];
            let id = l.panel_designs.get(key).copied().unwrap_or(l.design);
            let mut row = a.cut_top(48.);
            button(ui, row.cut_left(185.), key, Scope);
            button(ui, row.cut_right(85.), "Next", Design(1));
            button(ui, row.cut_left(90.), "Prev", Design(-1));
            ui.center(&format!("Finish {} / 61", id + 1), row, 15., 600, c.text);
            text(ui, a.cut_top(35.), "Change the target on the left. Choosing Every panel clears individual overrides.");
            let mut sample = a.cut_top(105.).inset(3., 4.);
            let w = sample.w / 5.;
            for i in -2..=2 {
                let r = sample.cut_left(w).inset(4., 4.);
                let n = (id as i32 + i).rem_euclid(61) as u8;
                let hue = 185. + (n.saturating_sub(1) % 12) as f32 * 30.;
                let swatch = if n == 0 { c.solid } else { Color::from_hsl(hue, 0.3 + ((n - 1) / 12) as f32 * 0.13, 0.22 + ((n - 1) / 12) as f32 * 0.045) };
                ui.p.fill_gradient(r, 13., &[(0., swatch), (1., swatch.mix(Color::BLACK, 0.5))], false);
                if i == 0 {
                    ui.p.stroke(r, 13., 2., c.accent);
                }
                ui.center(&(n + 1).to_string(), r, 16., 600, Color::WHITE);
                ui.spot(r, "Choose finish", 12., Act::Desk(Design(i)));
            }
            text(ui, a.cut_top(30.), "Accent");
            let mut row = a.cut_top(46.);
            let w = row.w / 8.;
            for hex in ["#83afff", "#74f3d3", "#77d58b", "#eed579", "#ff9a65", "#ff808f", "#f78bd6", "#b6a1ff"] {
                let r = row.cut_left(w).inset(6., 5.);
                ui.p.fill(r, 11., Color::parse(hex).unwrap());
                ui.spot(r, hex, 10., Act::Desk(Accent(hex.into())));
            }
            text(ui, a.cut_top(38.), "Alt+Tab");
            for chunk in LAYOUTS.chunks(3) {
                let mut row = a.cut_top(48.);
                let w = row.w / 3.;
                for &label in chunk {
                    let i = LAYOUTS.iter().position(|s| *s == label).unwrap() as u8;
                    ui.button(row.cut_left(w).inset(3., 3.), None, label, if l.switcher == i { Kind::Primary } else { Kind::Normal }, Act::Desk(Layout(i)));
                }
            }
            let mut row = a.cut_top(44.);
            button(ui, row.cut_left(170.), "Panel picture…", Photo);
            if d.photo.is_some() || !l.panel_picture.is_empty() {
                button(ui, row.cut_left(154.), "Clear picture", RemovePhoto);
            }
            go(ui, row, "Appearance settings", What::Settings(crate::state::Page::Look));
        }
        Calls => {
            text(ui, a.cut_top(40.), "Microphone in use");
            for name in st.in_use.microphone.iter().take(4) {
                text(ui, a.cut_top(30.), &util::file_stem(name));
            }
            if st.in_use.microphone.is_empty() {
                text(ui, a.cut_top(35.), "No microphone activity detected.");
            }
            let mut row = a.cut_top(55.);
            button(ui, row.cut_left(row.w * 0.38), "Toggle communications mic", Mic);
            ui.button(row.cut_left(130.).inset(3., 3.), None, "Mute sound", Kind::Normal, Act::Mute);
            go(ui, row, "Output and app volumes", What::Quick(Quick::Sound));
            text(ui, a.cut_top(29.), "Windows microphone · also affects other apps");
            let off = pager(ui, a.cut_bottom(40.), st.sound.inputs.len(), 3);
            for dev in st.sound.inputs.iter().skip(off).take(3) {
                ui.button(a.cut_top(42.).inset(3., 3.), None, &dev.name, if st.sound.input == dev.id { Kind::Primary } else { Kind::Normal }, Act::Desk(Input(dev.id.clone())));
            }
            if let Some(w) = st.wins.iter().find(|w| util::file_stem(&w.exe).eq_ignore_ascii_case("discord")) {
                let mut row = a.cut_top(50.);
                ui.button(row.cut_left(row.w / 2.).inset(3., 3.), None, "Open Discord", Kind::Primary, Act::Window(w.hwnd));
                button(ui, row, "Disconnect call", Fetch(Request::Leave(w.hwnd)));
            }
        }
        _ => net::draw(ui, a, t),
    }
}

fn parse_lrc(s: &str) -> Vec<(f64, String)> {
    let mut lines: Vec<_> = s
        .lines()
        .filter_map(|line| {
            let (at, words) = line.trim_start_matches('\u{feff}').strip_prefix('[')?.split_once(']')?;
            let (m, s) = at.split_once(':')?;
            let seconds = s.parse::<f64>().ok()?;
            if !(0.0..60.0).contains(&seconds) {
                return None;
            }
            Some((m.parse::<u32>().ok()? as f64 * 60. + seconds, words.trim().to_owned()))
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}
fn lyric_name(st: &State) -> String {
    st.track
        .as_ref()
        .map(|t| {
            let base = format!("{} - {}", t.artist, t.title);
            let safe: String = base.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).take(90).collect();
            format!("{safe}.lrc")
        })
        .unwrap_or_default()
}
impl App {
    pub fn check_reminders(&mut self) {
        let now = self.st.now.div_euclid(60);
        if self.st.desk.minute == now || self.run.trial || self.run.hands_off {
            return;
        }
        self.st.desk.minute = now;
        let mut due = vec![];
        let mut again = vec![];
        for event in self.st.own.iter().filter(|e| e.start.div_euclid(60) == now) {
            due.push(event.title.as_str());
            let lower = event.title.to_ascii_lowercase();
            let day = smooth_core::date::Date::of(event.start);
            let lower = lower.strip_prefix("alarm ").unwrap_or(&lower);
            let next = if lower.starts_with("monthly ") {
                day.add_months(1)
            } else if lower.starts_with("weekly ") {
                day.add(7)
            } else if lower.starts_with("daily ") {
                day.add(1)
            } else {
                continue;
            };
            let start = next.at(smooth_core::date::minutes(event.start));
            if !self.st.own.iter().any(|e| e.start == start && e.title == event.title) {
                again.push(store::OwnEvent { title: event.title.clone(), start });
            }
        }
        if !due.is_empty() && !self.quiet() {
            let alarm = due.iter().any(|s| s.to_ascii_lowercase().starts_with("alarm"));
            if alarm {
                unsafe {
                    let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK);
                }
            }
            self.say(if alarm { "Alarm" } else { "Reminder" }, &due.join("  ·  "));
        }
        if !again.is_empty() {
            self.st.own.extend(again);
            self.events_changed();
        }
    }
    pub fn auto_note(&mut self) {
        if self.st.desk.changed && self.panel() == Some(&What::Desk(Notes)) {
            self.desk_action(Autosave);
        }
    }
    pub fn load_photo(&mut self, path: String) {
        self.st.desk.pending_photo = Some(path.clone());
        let link = self.link.clone();
        util::thread("panel picture", move || {
            let p = smooth_platform::image::load(&path, 768).ok();
            link.send(crate::jobs::Msg::ThemePhoto(path, p));
        });
    }
    pub fn ring_enabled(&self) -> bool {
        self.st.cfg.general.download_ring && Transfers.enabled(&self.st) && !self.run.trial && !self.run.hands_off
    }
    pub fn check_transfers(&mut self) {
        if !self.ring_enabled() || self.st.desk.ring_busy {
            return;
        }
        if self.panel() == Some(&What::Desk(Transfers)) {
            self.later(Tick::CheckTransfers, 3000);
            return;
        }
        let link = self.link.clone();
        self.st.desk.ring_busy = true;
        let mut next = self.st.desk.ring.successor();
        util::thread("Download meter", move || {
            net::downloads(&mut next);
            link.send(crate::jobs::Msg::Ring(next));
        });
    }
    pub fn ring_result(&mut self, r: Response) {
        self.st.desk.ring_busy = false;
        if !self.ring_enabled() {
            return;
        }
        let changed = r.total != self.st.desk.ring.total || r.frac != self.st.desk.ring.frac;
        let delay = if r.lines.is_empty() { 14000 } else { 2400 };
        self.st.desk.ring = r;
        if changed {
            self.dirty |= topic::PILL;
        }
        self.later(Tick::CheckTransfers, delay);
    }
    pub fn desk_prepare(&mut self, t: Tool) {
        self.st.desk.page = 0;
        self.st.desk.busy = false;
        self.st.desk.name_slot = None;
        self.st.desk.info.clear();
        self.st.desk.generation += 1;
        self.st.drafts.remove(&Field::Desk(9));
        self.st.desk.response = Response::default();
        match t {
            Notes => {
                self.st.desk.read_notes();
                if !self.st.desk.changed {
                    self.st.drafts.remove(&Field::Desk(2));
                }
                self.set_field(Some(Field::Desk(2)));
            }
            Keys => {
                self.st.drafts.insert(Field::Desk(10), TextBox::new(&self.st.cfg.general.tool_keys));
            }
            Lyrics => {
                let name = lyric_name(&self.st);
                let dir = file("Lyrics");
                let _ = fs::create_dir_all(&dir);
                let path = dir.join(&name);
                self.st.desk.lyrics = if path.metadata().is_ok_and(|m| m.is_file() && m.len() < 524288) { fs::read_to_string(path).map(|s| parse_lrc(&s)).unwrap_or_default() } else { vec![] };
                self.st.desk.song = name;
                if self.st.cfg.general.lyric_lookup && self.st.desk.lyrics.is_empty() {
                    if let Some(t) = &self.st.track {
                        self.desk_action(Fetch(Request::TimedText(t.title.clone(), t.artist.clone(), t.duration.round() as u64)));
                    }
                }
            }
            Calc => self.set_field(Some(Field::Desk(1))),
            Agenda => {
                self.st.day = self.st.today();
                self.set_field(Some(Field::Agenda));
            }
            Transfers => self.desk_action(Fetch(Request::Downloads)),
            Mail => net::prefill(&mut self.st),
            Phone => self.desk_action(Fetch(Request::Phones)),
            _ => {}
        }
    }
    pub fn desk_refresh(&mut self) {
        if self.panel() == Some(&What::Desk(Transfers)) && !self.st.desk.busy {
            self.desk_action(Fetch(Request::Downloads));
        }
    }
    pub fn desk_result(&mut self, r: Response) {
        if self.st.desk.generation != r.id || !matches!(self.panel(), Some(What::Desk(_))) {
            return;
        }
        self.st.desk.busy = false;
        if matches!(r.status.as_str(), "Action sent to KDE Connect" | "Text sent to KDE Connect") {
            self.st.drafts.remove(&Field::Desk(6));
        }
        if let Some(raw) = &r.timed_text {
            self.st.desk.lyrics = parse_lrc(raw);
        }
        self.st.desk.info = r.status.clone();
        self.st.desk.response = r;
        if self.panel() == Some(&What::Desk(Transfers)) {
            self.later(Tick::DeskRefresh, 1800);
        }
        self.dirty |= topic::VIEW;
    }
    pub fn desk_enter(&mut self, id: u8) {
        match id {
            1 => self.desk_action(Key("=".into())),
            2 | 4 => self.desk_action(Write),
            10 => self.desk_action(Bind),
            3 | 11 => {
                if let Some(i) = self.st.desk.name_slot {
                    let pages: Vec<_> = self.st.draft(Field::Desk(11)).split_whitespace().map(str::to_owned).collect();
                    if pages.len() > 8 || !pages.iter().all(|p| crate::workspaces::valid_page(p)) {
                        self.st.desk.info = "Enter up to eight valid https:// links.".into();
                        self.dirty |= topic::VIEW;
                        return;
                    }
                    self.st.desk.spaces[i].pages = pages;
                    self.st.desk.name_slot = None;
                    self.st.desk.info = "Workspace updated".into();
                    self.st.desk.spaces[i].name = self.st.draft(Field::Desk(3)).trim().chars().take(25).collect();
                    self.save_spaces();
                    self.set_field(None);
                    self.dirty |= topic::VIEW;
                }
            }
            9 => self.desk_action(Fetch(Request::Inbox)),
            _ => {}
        }
    }
    fn draft_tool(&mut self, id: u8, s: &str) {
        self.st.drafts.insert(Field::Desk(id), TextBox::new(s));
        self.set_field(Some(Field::Desk(id)));
    }
    pub fn finish_note(&mut self) {
        if self.st.desk.changed && !self.st.draft(Field::Desk(2)).trim().is_empty() {
            self.desk_action(Write);
            if self.st.desk.changed {
                self.say("Note could not be saved", "The text is still in the notebook field.");
            }
        }
    }
    pub fn desk_action(&mut self, action: Action) {
        self.dirty |= topic::VIEW | topic::EDIT;
        match action {
            QuickText(s) => self.draft_tool(6, s),
            Visible(t) => self.set(|c| {
                let v = &mut c.general.hidden_tools;
                if v.iter().any(|n| n == t.name()) {
                    v.retain(|n| n != t.name());
                } else {
                    v.push(t.name().into());
                }
            }),
            AutoUpdate => self.set(|c| {
                c.general.auto_install ^= true;
                if c.general.auto_install {
                    c.general.updates = true
                }
            }),
            WatchDownloads => self.set(|c| c.general.download_ring ^= true),
            AutoCodes => self.set(|c| {
                c.alerts.copy_codes ^= true;
                if c.alerts.copy_codes {
                    c.alerts.codes = true;
                }
            }),
            Menus => self.set(|c| c.look.classic_menus ^= true),
            Online => {
                self.set(|c| c.general.lyric_lookup ^= true);
                if self.panel() == Some(&What::Desk(Lyrics)) {
                    self.desk_prepare(Lyrics);
                }
            }
            RemovePhoto => {
                self.st.desk.pending_photo = None;
                self.st.desk.photo = None;
                self.set(|c| c.look.panel_picture.clear());
                self.dirty |= topic::ALL;
            }
            Photo => {
                let link = self.link.clone();
                util::thread("Pick a photo", move || {
                    if let Some(path) = crate::pick::picture() {
                        link.send(crate::jobs::Msg::LoadPhoto(path));
                    }
                });
            }
            Bind => {
                let s = self.st.draft(Field::Desk(10)).trim().to_ascii_uppercase();
                if !s.is_empty() && (s.len() != 5 || !s.bytes().all(|c| c.is_ascii_uppercase()) || s.bytes().enumerate().any(|(i, c)| s.as_bytes()[..i].contains(&c))) {
                    self.st.desk.info = "Use five distinct letters, or leave the field blank.".into();
                    return;
                }
                self.set(|c| c.general.tool_keys = s);
                self.st.desk.info = "Shortcuts saved".into();
            }
            Slot(n, save) => self.workspace(n, save),
            Silence(i) => {
                self.st.desk.spaces[i].quiet ^= true;
                self.save_spaces();
            }
            Record => {
                self.set(|c| c.general.remember_session ^= true);
                if self.st.cfg.general.remember_session {
                    self.auto_session();
                } else {
                    self.st.desk.last.clear();
                    self.st.desk.spaces[0] = Space::default();
                    let _ = fs::remove_file(file("session.json"));
                }
            }
            Quiet => self.st.desk.quiet ^= true,
            Page(n) => self.st.desk.page = n,
            Rename(i) => {
                self.st.desk.name_slot = Some(i);
                self.draft_tool(11, &self.st.desk.spaces[i].pages.join(" "));
                self.draft_tool(3, &self.st.desk.spaces[i].name.clone());
            }
            Scope => self.st.desk.scope = (self.st.desk.scope + 1) % SCOPES.len(),
            Design(n) => {
                let key = SCOPES[self.st.desk.scope];
                self.set(|c| {
                    let l = &mut c.look;
                    let current = l.panel_designs.get(key).copied().unwrap_or(l.design);
                    let value = (current as i32 + n).rem_euclid(61) as u8;
                    if key == SCOPES[0] {
                        l.design = value;
                        l.panel_designs.clear();
                    } else {
                        l.panel_designs.insert(key.into(), value);
                    }
                });
            }
            Accent(s) => self.set(|c| c.look.accent = s),
            Layout(i) => self.set(|c| c.look.switcher = i),
            Refresh => {
                if let Some(What::Desk(t)) = self.panel().cloned() {
                    self.desk_prepare(t)
                }
            }
            New => {
                self.finish_note();
                if self.st.desk.changed && !self.st.draft(Field::Desk(2)).trim().is_empty() {
                    return;
                }
                self.st.desk.editing = None;
                self.draft_tool(2, "");
            }
            Edit(i) => {
                let path = self.st.desk.notes.get(i).map(|n| n.0.clone());
                self.finish_note();
                if self.st.desk.changed && !self.st.draft(Field::Desk(2)).trim().is_empty() {
                    return;
                }
                let Some(i) = self.st.desk.notes.iter().position(|n| Some(&n.0) == path.as_ref()) else { return };
                if let Some((_, s)) = self.st.desk.notes.get(i).cloned() {
                    let value = s.strip_prefix("[ ] ").or_else(|| s.strip_prefix("[x] ")).unwrap_or(&s);
                    let (book, body) = value.split_once(" · ").unwrap_or(("", value));
                    self.st.desk.editing = Some(i);
                    self.draft_tool(4, book);
                    self.draft_tool(2, body);
                }
            }
            Check(i) => {
                if let Some((path, s)) = self.st.desk.notes.get_mut(i) {
                    let value = if let Some(t) = s.strip_prefix("[x] ") { format!("[ ] {t}") } else { format!("[x] {}", s.strip_prefix("[ ] ").unwrap_or(s)) };
                    if fs::read_to_string(&*path).as_ref().ok() == Some(s) && store::write_atomic(path, value.as_bytes()).is_ok() {
                        *s = value;
                    } else {
                        self.st.desk.info = "File changed. Reopen Notebooks to refresh.".into();
                    }
                }
            }
            Write | Autosave => {
                let auto = matches!(action, Autosave);
                let body = self.st.draft(Field::Desk(2)).trim();
                if body.is_empty() {
                    return;
                }
                let book = self.st.draft(Field::Desk(4)).trim();
                let existing = self.st.desk.editing.and_then(|i| self.st.desk.notes.get(i));
                let checked = existing.is_some_and(|(_, s)| s.starts_with("[x] "));
                let data = format!("{} {} · {body}", if checked { "[x]" } else { "[ ]" }, if book.is_empty() { "Inbox" } else { book });
                let mut created = None;
                let result = if let Some((p, prior)) = existing {
                    if fs::read_to_string(p).ok().as_ref() != Some(prior) {
                        self.st.desk.info = "File changed outside Smooth. Reopen Notebooks first.".into();
                        return;
                    }
                    store::write_atomic(p, data.as_bytes())
                } else {
                    use std::io::Write;
                    let name = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                    let p = file(&format!("Notebooks/{name}.txt"));
                    created = Some(p.clone());
                    fs::File::create_new(p).and_then(|mut f| f.write_all(data.as_bytes()))
                };
                if result.is_ok() {
                    self.st.desk.changed = false;
                    let d = &mut self.st.desk;
                    if let Some(p) = created {
                        d.notes.insert(0, (p, data));
                        d.editing = Some(0);
                        d.page = 0;
                    } else if let Some(i) = d.editing {
                        d.notes[i].1 = data;
                    }
                    if !auto {
                        d.editing = None;
                        self.draft_tool(2, "");
                    }
                    self.st.desk.info = "Saved locally".into();
                } else {
                    self.st.desk.info = "Could not write this note".into();
                }
            }
            Key(k) => {
                let mut t = self.st.draft(Field::Desk(1)).to_string();
                if k == "⌫" {
                    t.pop();
                } else if k == "=" {
                    let comma = smooth_platform::util::decimal_comma();
                if let Some(v) = calc::eval(&t, comma, smooth_platform::util::thousand_points()) {
                        let val = calc::show(v, comma);
                        let tape = &mut self.st.desk.tape;
                        tape.insert(0, (t, val.clone()));
                        tape.truncate(40);
                        let _ = store::save(&file("calculator.json"), tape);
                        self.st.desk.page = 0;
                        t = val.replace(' ', "");
                    }
                } else {
                    t.push_str(&k);
                }
                self.draft_tool(1, &t);
            }
            Recall(i) => {
                if let Some((_, val)) = self.st.desk.tape.get(i) {
                    self.draft_tool(1, &val.replace(' ', ""));
                }
            }
            Clear => {
                self.st.desk.tape.clear();
                let _ = store::save(&file("calculator.json"), &self.st.desk.tape);
                self.draft_tool(1, "");
            }
            Input(id) => {
                let _ = self.to.audio.send(audio::Cmd::Device(id));
            }
            Mic => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMic);
            }
            Forget => net::forget(&mut self.st),
            Fetch(req) => net::dispatch(&mut self.st, self.link.clone(), req),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_timestamps_and_web_pages() {
        assert_eq!(parse_lrc("[00:02.50]B\n[artist:test]\n[00:01.25]A")[0].0, 1.25);
        for x in ["file:///c:/", "javascript:x", "https://x.com\nother", "https://bad host/"] {
            assert!(!crate::workspaces::valid_page(x));
        }
        assert!(crate::workspaces::valid_page("https://example.org/start"));
    }
    #[test]
    fn free_time_respects_overlap_and_day_edges() {
        assert_eq!(free(vec![(0, 9 * 3600), (8 * 3600, 10 * 3600), (11 * 3600, 21 * 3600)], 0), vec!["10:00 – 11:00     ·     60 min"]);
    }
}
