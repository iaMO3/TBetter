//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

// Ribbon and carousel stay centred around the highlighted window. The map
// groups windows by display and keeps the keyboard's original window order.
fn layout(st: &State, ctx: Ctx) -> (usize, usize, f32, f32) {
    let n = st.switch.len().max(1);
    let w = ctx.w * 0.86 - PAD * 2.;
    let h = ctx.h * 0.74 - PAD * 2.;
    let rows = |height: f32| ((h / height).floor() as usize).max(1).min(n);
    match st.cfg.look.switcher {
        1 | 2 => {
            let count = n.min(if st.cfg.look.switcher == 1 { 3 } else { 5 });
            let width = (w / count as f32).min(if st.cfg.look.switcher == 1 { 410. } else { 242. });
            (count, count, width, (width * 0.61 + HEAD).min(h))
        }
        3 => (1, rows(52.), w.min(570.), 52.),
        4 => {
            let cols = groups(st).len().max(1);
            let count = rows(128.);
            (cols, count * cols, (w / cols as f32).min(345.), 128.)
        }
        5 => {
            let cols = n.min(((w / 100.).floor() as usize).max(1));
            (cols, rows(90.) * cols, 100., 90.)
        }
        _ => {
            let (cols, w, h) = grid(n, ctx);
            (cols, n, w, h)
        }
    }
}
fn groups(st: &State) -> Vec<(isize, Vec<isize>)> {
    let mut v: Vec<(isize, Vec<isize>)> = vec![];
    for &id in &st.switch {
        let mon = st.wins.iter().find(|w| w.hwnd == id).map_or(0, |w| w.monitor);
        if let Some((_, ws)) = v.iter_mut().find(|(m, _)| *m == mon) {
            ws.push(id)
        } else {
            v.push((mon, vec![id]));
        }
    }
    v.sort_by_key(|x| x.0);
    v
}
fn offset(sel: usize, n: usize, cap: usize) -> usize {
    sel.saturating_sub(cap / 2).min(n.saturating_sub(cap))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (cols, count, w, h) = layout(st, ctx);
    let rows = if st.cfg.look.switcher == 4 { groups(st).iter().map(|x| x.1.len()).max().unwrap_or(1).min(count / cols) } else { n.min(count).div_ceil(cols) };
    ((cols as f32 * w + 2. * PAD).max(260.), rows as f32 * h + 2. * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let (cols, count, w, h) = layout(st, ui.ctx);
    let mode = st.cfg.look.switcher;
    let screens = if mode == 4 { groups(st) } else { vec![] };
    let start = offset(st.selected, st.switch.len(), count);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (col, row) = if mode == 4 {
            let Some((col, (_, list))) = screens.iter().enumerate().find(|(_, g)| g.0 == win.monitor) else { continue };
            let selected = list.iter().position(|x| Some(x) == st.switch.get(st.selected)).unwrap_or_default();
            let skip = offset(selected, list.len(), count / cols);
            let Some(row) = list.iter().skip(skip).take(count / cols).position(|x| x == hwnd) else { continue };
            (col, row)
        } else {
            if i < start || i >= start + count {
                continue;
            }
            let j = if mode == 1 { (i + count + count / 2 - st.selected) % count } else { i - start };
            (j % cols, j / cols)
        };
        let mut r = rect(left + col as f32 * w, a.y + row as f32 * h, w, h).inset(4., 4.);
        if mode == 1 && i != st.selected {
            r = r.center(r.w * 0.81, r.h * 0.81);
        }
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        if mode == 5 {
            ui.picture(&IconRef::App(id), r.center(40., 40.).offset(0., -10.));
            ui.center(&win.title, r.center(r.w - 8., 20.).offset(0., 24.), 11., 500, c.text);
            continue;
        }
        let mut t = rect(r.x + 10., if mode == 3 { r.cy() - 11. } else { r.y + 5. }, r.w - 14., 22.);
        if mode == 4 {
            ui.center(&(col + 1).to_string(), t.cut_left(17.), 11., 600, c.accent);
        }
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        if mode == 3 {
            continue;
        }
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        } else {
            ui.out.thumbs.push((*hwnd, shot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn all_modes_keep_the_selection_and_fit() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        for n in [1, 2, 3, 19, 48] {
            st.switch = (1..=n).collect();
            st.wins = st
                .switch
                .iter()
                .map(|&id| smooth_platform::wins::Win { hwnd: id, monitor: id % 3, title: String::new(), exe: String::new(), aumid: String::new(), pid: 0, minimized: false })
                .collect();
            for mode in 0..=5 {
                st.cfg.look.switcher = mode;
                for (w, h) in [(900., 1600.), (1680., 1050.), (1920., 1080.)] {
                    let ctx = Ctx { apps: 0, monitor: 0, w, h };
                    let (x, y) = size(&st, ctx);
                    assert!(x <= w && y <= h && x > 0. && y > 0.);
                    let (_, count, _, _) = layout(&st, ctx);
                    for i in 0..n as usize {
                        let first = offset(i, n as usize, count);
                        assert!((first..first + count).contains(&i));
                    }
                }
            }
        }
    }
    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
