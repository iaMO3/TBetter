//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 78.0;
pub(crate) const APP_ROW: f32 = 44.0;
const HEADER: f32 = 40.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// Only the neutral home page can move between overlays. Include the exact
/// actions and pictures as well as their labels so a changed shortcut, window
/// or recent file can never inherit the previous page's hit targets.
pub(crate) fn home_key(st: &State, scale: f32) -> Option<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if st.start_library || st.start_index || !st.draft(Field::Search).is_empty()
        || st.field != Some(Field::Search) || !st.cfg.bar.floating_panels { return None; }
    let mut h = DefaultHasher::new();
    let icons = st.icons.borrow();
    let image = |id: &str| icons.get(id).and_then(|b| b.as_ref()).map(std::rc::Rc::as_ptr);
    (scale.to_bits(), &st.user, &st.cfg.general.name, st.cfg.search.all_apps,
        st.cfg.search.recent, st.cfg.bar.corner_radius.to_bits()).hash(&mut h);
    let pins = st.cfg.bar.start_pins.as_deref().unwrap_or_else(|| st.pins());
    pins.hash(&mut h);
    for id in pins {
        let key = st.cfg.bar.icons.get(id).unwrap_or(id);
        (key, st.app_name(id), image(key)).hash(&mut h);
    }
    if st.cfg.search.recent {
        for (name, path) in st.recent.iter().take(6) {
            (name, path, image(path)).hash(&mut h);
        }
        for win in st.wins.iter().take(6usize.saturating_sub(st.recent.len())) {
            let id = st.owner.get(&win.hwnd).unwrap_or(&win.exe);
            (win.hwnd, win.pid, &win.title, id, st.app_name(id), image(id)).hash(&mut h);
        }
    }
    Some(h.finish())
}

#[test]
fn only_reuse_identical_start_pages() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
    let mut st = State::new(Default::default(), look);
    st.cfg.bar.floating_panels = true;
    st.cfg.search.recent = true;
    st.field = Some(Field::Search);
    let key = home_key(&st, 1.).unwrap();
    assert_ne!(Some(key), home_key(&st, 1.25));
    st.recent.push(("File".into(), "a.txt".into()));
    let recent = home_key(&st, 1.).unwrap();
    assert_ne!(key, recent);
    st.recent[0].1 = "b.txt".into();
    assert_ne!(Some(recent), home_key(&st, 1.));
    st.start_library = true;
    assert!(home_key(&st, 1.).is_none());
    st.start_library = false;
    st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new("hello"));
    assert!(home_key(&st, 1.).is_none());
}

/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let list = list_height(st).min(if st.start_library { APP_ROW * 10.0 } else { TILE * 6.0 });
    (596.0f32.min(ctx.w - 24.0), (PAD * 2.0 + 44.0 + 8.0 + HEADER + list + 54.0).min(ctx.h - 24.0))
}

fn list_height(st: &State) -> f32 {
    if st.start_index {
        return (alphabet(st).len().div_ceil(6) as f32 * 76.).max(APP_ROW * 10.);
    }
    if st.start_library {
        return listed(st).len().max(1) as f32 * APP_ROW;
    }
    let pins = pinned(st).len().div_ceil(COLS).max(1) as f32;
    let rows = recommendations(st).div_ceil(2);
    pins * TILE + if rows > 0 { 36.0 + rows as f32 * 54.0 } else { 0.0 }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(if searching(st) { 48.0 } else { 44.0 });
    ui.p.stroke(top, 14.0, 1.0, c.line);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    if searching(st) {
        a.cut_top(12.0);
        return results(ui, a);
    }
    a.cut_top(8.0);
    let mut heading = a.cut_top(HEADER).inset(6.0, 0.0);
    if st.cfg.search.all_apps {
        let (text, icon) = if st.start_library { (tr("Back"), g::BACK) } else { (tr("All apps"), g::APPS) };
        let width = ui.p.measure(text, 13.0, 600) + 46.0;
        let action = if st.start_index { Act::StartIndex(false, None) } else { Act::StartLibrary(!st.start_library) };
        ui.button(heading.cut_right(width).inset(0.0, 6.0), Some(icon), text, Kind::Normal, action);
        if st.start_library && !st.start_index {
            heading.cut_right(7.);
            ui.button(heading.cut_right(59.).inset(0., 6.), None, "A–Z", Kind::Normal, Act::StartIndex(true, None));
        }
    }
    ui.text(if st.start_index { tr("Choose a letter") } else if st.start_library { tr("All apps") } else { tr("Pinned") }, heading, 13.5, 600, c.text);
    let mut foot = a.cut_bottom(40.0);
    ui.p.fill(rect(foot.x, foot.y - 5.0, foot.w, 1.0), 0.0, c.line);
    a.cut_bottom(14.0);
    ui.out.body = Some((a, list_height(st)));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.p.circle(b.cx(), b.cy(), 16.0, c.card);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recommendations(st: &State) -> usize {
    if st.cfg.search.recent { (st.recent.len() + st.wins.len()).min(6) } else { 0 }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 18.0, q.y + 9.0, 36.0, 36.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub(crate) fn group(name: &str) -> char {
    name.trim_start().chars().next().filter(|c| c.is_alphabetic()).map(smooth_core::search::fold).and_then(|c| c.to_uppercase().next()).unwrap_or('#')
}

fn alphabet(st: &State) -> Vec<(char, bool)> {
    let mut letters: std::collections::BTreeSet<_> = listed(st).iter().map(|a| group(&a.name)).collect();
    let mut choices: Vec<_> = std::iter::once('#').chain('A'..='Z').map(|c| (c, letters.remove(&c))).collect();
    choices.extend(letters.into_iter().map(|c| (c,true)));
    choices
}

#[test]
fn library_switches_keep_the_search_field_but_typing_changes_page() {
    use super::{key, change, Change};
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
    let mut st = State::new(Default::default(), look);
    let home = key(&st, &What::Start, 0);
    st.start_library = true;
    let library = key(&st, &What::Start, 0);
    assert!(change(&home, &library) == Change::Content);
    st.start_index = true;
    assert!(change(&library, &key(&st, &What::Start, 0)) == Change::Content);
    st.start_index = false;
    st.drafts.entry(Field::Search).or_default().insert("a");
    assert!(change(&library, &key(&st, &What::Start, 0)) == Change::Page);
}

#[test]
fn alphabet_jumps_to_first_app_and_marks_missing_letters() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
    let mut st = State::new(Default::default(), look);
    st.cfg.search.all_apps = true;
    st.start_library = true;
    st.apps = ["7-Zip", "Arke", "Chrome", "Éditeur", "Explorer", "Zoom", "تقويم"].into_iter()
        .map(|name| smooth_platform::apps::App { name:name.into(), ..Default::default() }).collect();
    let keys = alphabet(&st);
    assert!(keys.contains(&('#', true)) && keys.contains(&('B', false)) && keys.contains(&('ت', true)));
    st.start_jump = Some('E');
    assert_eq!(jump_offset(&st), APP_ROW * 3. - 12.);
    st.start_jump = Some('Z');
    assert_eq!(jump_offset(&st), APP_ROW * 5. - 12.);
    st.start_jump = Some('B');
    assert_eq!(jump_offset(&st), 0.);
}

pub fn jump_offset(st: &State) -> f32 {
    let i = st.start_jump.and_then(|letter| listed(st).iter().position(|a| group(&a.name) == letter)).unwrap_or(0);
    (i as f32 * APP_ROW - 12.).max(0.)
}

fn letter_picker(ui: &mut Ui) {
    let mut area = ui.p.area().inset(6., 4.);
    let c = ui.c;
    for row in alphabet(ui.st).chunks(6) {
        for (&(letter, enabled), cell) in row.iter().zip(area.cut_top(76.).columns(6, 8.)) {
            let button = cell.inset(0., 4.);
            let label = letter.to_string();
            let on = ui.st.start_jump == Some(letter);
            ui.p.fill(button, 15., if on { c.accent.alpha(0.22) } else if enabled { c.card } else { c.text.alpha(0.025) });
            if enabled {
                ui.spot(button, &label, 15., Act::StartIndex(false, Some(letter)));
            }
            ui.center(&label, button, 20., 600, if on { c.accent } else if enabled { c.text } else { c.faint });
        }
    }
}

/// Keep actions for the keyboard, but build artwork only for the current strip.
pub fn library(ui: &mut Ui, actions: bool) {
    let apps = listed(ui.st);
    let mut area = ui.p.area();
    if actions {
        ui.out.spots.reserve(apps.len());
    }
    // Build the complete keyboard/accessibility order once. For subsequent
    // strips jump directly to their rows, including partially clipped rows.
    let visible = ui.p.visible_area();
    let first = if actions { 0 } else { (visible.y / APP_ROW).floor() as usize };
    let end = if actions { apps.len() } else { (visible.bottom() / APP_ROW).ceil() as usize };
    area.cut_top(first as f32 * APP_ROW);
    for (n, app) in apps.iter().enumerate().take(end).skip(first) {
        let mut row = area.cut_top(APP_ROW);
        let index = row.cut_left(39.0);
        row.cut_right(7.0);
        if actions {
            ui.spot(row.inset(0.0, 1.0), &app.name, 11.0, Act::Launch(app.id.clone())).alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
        }
        if !actions && !ui.p.sees(index) { continue; }
        let initial = group(&app.name);
        if n == 0 || group(&apps[n-1].name) != initial {
            if actions {
                ui.spot(index.inset(2., 4.), &initial.to_string(), 10., Act::StartIndex(true, Some(initial))).tip = Some(tr("Choose a letter").into());
            }
            if !ui.p.sees(index) { continue; }
            ui.p.fill(index.center(28., 28.), 9., ui.c.accent.alpha(0.105));
            ui.center(&initial.to_string(), index, 14.0, 600, ui.c.accent);
            if n > 0 {
                ui.p.fill(rect(row.x + 6.0, row.y, row.w - 12.0, 1.0), 0.0, ui.c.line);
            }
        }
        if !ui.p.sees(row) { continue; }
        let key = ui.st.cfg.bar.icons.get(&app.id).unwrap_or(&app.id);
        let image = row.cut_left(48.0).center(28.0, 28.0);
        if let Some(icon) = ui.st.library_icons.get(key) {
            ui.p.image_fit(icon, image, 1.);
        } else {
            ui.picture(&IconRef::App(key.clone()), image);
        }
        row.cut_left(4.0);
        ui.text(&app.name, row, 14.0, 400, ui.c.text);
    }
}

pub fn body(ui: &mut Ui) {
    if ui.st.start_index { return letter_picker(ui); }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if st.start_library {
        return library(ui, true);
    }
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
    let count = recommendations(st);
    if count == 0 {
        return;
    }
    ui.text(tr("Recommended"), a.cut_top(36.0).inset(6.0, 0.0), 13.5, 600, c.text);
    for row in (0..count).step_by(2) {
        for (i, cell) in (row..count).zip(a.cut_top(54.0).columns(2, 8.0)) {
            let (title, detail, picture, act, menu) = if let Some((name, path)) = st.recent.get(i) {
                (name, tr("Recent").to_string(), IconRef::File(path.clone()), Act::Url(path.clone()), Menu::File(path.clone()))
            } else {
                let win = &st.wins[i - st.recent.len()];
                let id = st.owner.get(&win.hwnd).unwrap_or(&win.exe);
                (&win.title, st.app_name(id), IconRef::App(id.clone()), Act::Window(win.hwnd), Menu::App(id.clone()))
            };
            let r = cell.inset(0.0, 2.0);
            ui.p.fill(r, 13.0, c.card);
            ui.spot(r, title, 13.0, act).alt = Act::Open(What::Menu(menu));
            let mut label = r.inset(10.0, 6.0);
            ui.picture(&picture, label.cut_left(32.0).center(28.0, 28.0));
            label.cut_left(8.0);
            ui.text(title, label.cut_top(21.0), 12.5, 600, c.text);
            ui.text(&detail, label, 11.5, 400, c.dim);
        }
    }
}

fn shortcuts() -> [(&'static str, &'static str); 4] {
    [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))]
}

// Called once after Start appears. Results never wait for this preparation.
pub fn prepare_labels(gfx: &smooth_compose::Gfx) {
    use smooth_compose::Align;
    let sh = &gfx.shared;
    sh.clear_labels();
    sh.prepare_symbol(g::SEARCH, 15.0, 18.0, 48.0);
    for glyph in [g::SHIELD, g::FOLDER, g::SETTINGS, g::PIN, g::UNPIN, g::DELETE] {
        sh.prepare_symbol(glyph, 14.0, 18.0, 32.0);
    }
    for (key, what) in shortcuts() {
        sh.prepare_label(key, 11.0, 600, Align::Center, sh.measure(key, 11.0, 600, None).0 + 12.0, 20.0);
        sh.prepare_label(what, 11.5, 400, Align::Left, sh.measure(what, 11.5, 400, None).0 + 18.0, 20.0);
    }
    // Pre-shape the fixed action column only while Start is open.
    let column = (800.0 - PAD * 2.0) * 0.4 - 28.0;
    sh.prepare_label(tr("Open"), 13.0, 600, Align::Center, column - 16.0, 36.0);
    for label in [tr("Run as administrator"), tr("Open file location"), tr("App settings"), tr("Pin to Start"),
        tr("Unpin from Start"), tr("Pin to the bar"), tr("Unpin from the bar"), tr("Uninstall…")] {
        sh.prepare_label(label, 13.0, 400, Align::Left, column - 38.0, 32.0);
    }
    for kind in [tr("App"), tr("Game"), tr("Command"), tr("Web"), tr("Settings")] {
        sh.prepare_label(kind, 11.5, 400, Align::Right, sh.measure(kind, 11.5, 400, None).0 + 4.0, ROW - 3.0);
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in shortcuts() {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
