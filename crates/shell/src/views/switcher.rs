//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use tbetter_core::i18n::tr;
use tbetter_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // Allow a small reduction in tile width to avoid an unnecessarily tall grid.
    // E.g. nine windows on a 1920x1080 screen fit 5+4 almost as large as 3+3+3.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        let empty = (cols * rows - n) as f32 / cols as f32;
        (wide / 2.6).ln().abs() + 0.75 * empty
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols);
    (cols, w, w / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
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
    let mut close = None;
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
        let (x,y) = if mode == 0 { cell(i, st.switch.len(), cols) } else { (col as f32,row as f32) };
        let mut r = rect(left + x * w, a.y + y * h, w, h).inset(4., 4.);
        if mode == 1 && i != st.selected {
            r = r.center(r.w * 0.81, r.h * 0.81);
        }
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = st.cfg.switcher.by_click.then_some(16.0);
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
        if st.pointed == Some(*hwnd) {
            close = Some((t.cut_right(24.0).center(24.0, 24.0), format!("{} {}", tr("Close"), win.title), *hwnd));
        } else if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        if mode == 3 {
            continue;
        }
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.plate(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    // Behind all the others, which keep their numbers while the pointer goes from one to the next.
    if let Some((r, label, hwnd)) = close {
        ui.icon_button(r, g::CLOSE, &label, Act::CloseWindow(hwnd));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Draw the windows given as (window, app, minimized), and say which have a live picture.
    fn drawn(st: &mut State, windows: &[(isize, &str, bool)]) -> Vec<isize> {
        out(st, windows).thumbs.iter().map(|t| t.0).collect()
    }
    fn out(st: &mut State, windows: &[(isize, &str, bool)]) -> Out {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        for &(hwnd, id, minimized) in windows {
            st.wins.push(tbetter_platform::wins::Win { hwnd, title: "Files".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.owner.insert(hwnd, id.into());
            st.switch.push(hwnd);
        }
        let st = &*st;
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(st, ctx);
        let mut out = Out::default();
        let gfx = tbetter_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui);
                out = ui.done();
            })
        })
        .unwrap();
        out
    }
    fn state() -> State {
        let look = tbetter_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        State::new(Default::default(), look)
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        assert_eq!(drawn(&mut state(), &[(1, "", false), (2, "", true)]), [1, 2]);
    }
    #[test]
    fn the_window_under_the_pointer_can_be_closed() {
        let mut st = state();
        st.pointed = Some(1);
        let is = out(&mut st, &[(1, "", false), (2, "", false)]).spots.into_iter().map(|s| s.act).collect::<Vec<_>>();
        assert!(matches!(is[..], [Act::Window(1), Act::Window(2), Act::CloseWindow(1)]), "the windows keep their places");
    }
    #[test]
    fn a_chosen_icon_is_shown_here_too() {
        let mut st = state();
        st.cfg.bar.icons.insert("a".into(), r"C:\a.png".into());
        drawn(&mut st, &[(1, "a", false), (2, "b", false)]);
        let mut asked: Vec<String> = st.wanted.borrow_mut().drain().collect();
        asked.sort();
        assert_eq!(asked, [r"C:\a.png", "a", "b"], "its own one as well, until the chosen one is there");
    }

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
        let mut st = State::new(Default::default(), tbetter_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        for n in [1, 2, 3, 19, 48] {
            st.switch = (1..=n).collect();
            st.wins = st
                .switch
                .iter()
                .map(|&id| tbetter_platform::wins::Win { hwnd: id, monitor: id % 3, title: String::new(), exe: String::new(), aumid: String::new(), pid: 0, minimized: false })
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
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn nine_windows_use_two_centered_rows_on_landscape_screens() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            assert_eq!(grid(8, ctx).0, 4);
            let (cols, tw, th) = grid(9, ctx);
            assert_eq!(cols, 5);
            assert_eq!(cell(5, 9, cols), (0.5, 1.0));
            assert_eq!(cell(8, 9, cols), (3.5, 1.0));
            assert!(cols as f32 * tw + 2.0 * PAD <= w * 0.86 + 0.01);
            assert!(2.0 * th + 2.0 * PAD <= h * 0.74 + 0.01);
            assert_eq!(grid(10, ctx).0, 5);
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 5));
    }
}
