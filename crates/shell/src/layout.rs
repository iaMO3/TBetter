//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 5.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Status | Island::Ai) || i.w > 0.0 || grown.is_some_and(|(k, _)| k == i.kind));
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let slot = bar::slot(*ctx);
        let (least, room) = (10.0 + slot, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, GAP);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.bar_on(ctx.monitor).edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        // The media player sits on the same centerline as the app icons.
        // Expanded notifications still grow away from the screen edge.
        let rest = if p.kind == Island::Pill { bar::pill_height(st, ctx.monitor).min(bar::PILL_H) } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st, ctx.monitor),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::pill_height(st, ctx.monitor).max(bar::PILL_H) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.bar_on(ctx.monitor).edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.bar_on(ctx.monitor).edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.bar_on(ctx.monitor).edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Position by the centre of the title bar's top edge, in local UI units.
/// Keep the entire sheet reachable after moving to a smaller display.
pub fn settings_at(ctx: Ctx, x: f32, y: f32) -> Rect {
    let (w, h) = crate::views::settings_size(ctx);
    rect((x - w / 2.).round().clamp(0., (ctx.w - w).max(0.)),
         y.round().clamp(0., (ctx.h - h).max(0.)), w, h)
}

pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    #[test]
    fn settings_stays_reachable_across_displays() {
        let (wide, _) = screen(1920., 1080.);
        let r = settings_at(wide, 800., 27.);
        assert_eq!((r.cx(), r.y), (800., 27.));
        let (small, _) = screen(720., 620.);
        let r = settings_at(small, 1200., 800.);
        assert_eq!((r.right(), r.bottom()), (720., 620.));
        let r = settings_at(small, -100., -43.);
        assert_eq!((r.x, r.y), (0., 0.));
    }

    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn provider_rings_and_keyboard_fit_landscape_and_portrait() {
        use smooth_core::{config::Detail, usage::{Plan, Window}};
        let sh = shared();
        for (w, h) in [(1920., 1080.), (1680., 1050.), (900., 1600.)] {
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Tray, Island::Status, Island::Ai];
            st.cfg.ai.detail = Detail::Rings;
            st.tasks = (0..14).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), pinned: true, windows: vec![] }).collect();
            st.keyboard_charge = smooth_platform::ak820::Status::Unavailable;
            st.key_est.calibrate(Some(10));
            let mut mouse = smooth_platform::tray::Icon::default();
            mouse.pin_key = "app:wirelessbattery:9".into();
            mouse.tip = "G Pro Wireless Mouse\n48%".into();
            mouse.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(mouse);
            for name in ["Codex", "Claude"] {
                let windows = vec![Window { label: String::new(), used: 33., length: 18000, resets_at: 0 }];
                st.accounts.push(Plan { id: name.to_lowercase(), maker: name.into(), name: name.into(), windows, ..Default::default() });
            }
            let shown = islands(&st, &sh, &mut ctx, None);
            for (kind, minimum) in [(Island::Ai, 74.), (Island::Tray, 76.)] {
                assert!(shown.iter().any(|(i, r)| *i == kind && r.w >= minimum && r.x >= 0. && r.right() <= w), "{kind:?} {shown:?}");
            }
        }
    }

    #[test]
    fn active_meter_switches_data_and_logo_with_no_layout_jump() {
        use smooth_core::usage::{Plan, Window};
        use crate::ai_focus::{detect, selected};
        let sh = shared();
        let (mut ctx, mut st) = screen(900., 1600.);
        st.cfg.ai.follow_active = true;
        st.cfg.ai.detail = smooth_core::config::Detail::Rings;
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Tray, Island::Status, Island::Ai];
        st.wins.push(smooth_platform::wins::Win {
            hwnd: 123, title: String::new(), exe: "chrome.exe".into(), aumid: String::new(), minimized: false, pid: 1, monitor: 1,
        });
        for (name, used) in [("Codex", 44.), ("Claude", 71.)] {
            let windows = vec![Window { label: String::new(), used, length: 18000, resets_at: 0 }];
            st.accounts.push(Plan { id: name.to_lowercase(), name: name.into(), maker: name.into(), windows, ..Default::default() });
        }
        for (title, name, usage) in [
            ("Codex - Google Chrome", "Codex", Some(44.)),
            ("Claude - Google Chrome", "Claude", Some(71.)),
            ("News", "Claude", Some(71.)),
            ("Google Gemini", "Gemini", None),
            ("ChatGPT", "ChatGPT", None),
            ("Codex", "Codex", Some(44.)),
        ] {
            detect(&mut st, 123, Some(title));
            let p = selected(&st).unwrap();
            assert_eq!(p.name, name);
            assert_eq!(p.windows.first().map(|w| w.used), usage);
            for (w, h) in [(900., 1600.), (1920., 1080.), (1680., 1050.)] {
                ctx.w = w;
                ctx.h = h;
                let shown = islands(&st, &sh, &mut ctx, None);
                assert_eq!(shown.iter().any(|(i, r)| *i == Island::Ai && r.w == 42.0), usage.is_some());
            }
        }
        st.cfg.ai.web_apps.insert("_crx_sample".into(), "Grok".into());
        st.wins[0].aumid = "Chrome._crx_sample.UserData.Profile1".into();
        assert!(detect(&mut st, 123, None));
        assert_eq!(selected(&st).unwrap().name, "Grok");
    }

    #[test]
    fn hidden_status_and_empty_meter_reclaim_their_width() {
        let sh = shared();
        for (w, h) in [(900., 1600.), (1680., 1050.), (1920., 1080.)] {
            let (mut ctx, mut st) = screen(w,h);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Status, Island::Ai];
            let full = bar::size(&st, &sh, ctx, Island::Status).0;
            st.cfg.bar.status = smooth_core::config::StatusItems {
                background: false, bluetooth: false, network: false, volume: false, battery: false,
                weather: false, weekday: false, date: false, clock: true, bell: false, microphone: false, camera: false,
            };
            let clock = bar::size(&st, &sh, ctx, Island::Status).0;
            assert!(clock > 0. && clock < full);
            st.cfg.bar.status.clock = false;
            let shown = islands(&st, &sh, &mut ctx, None);
            assert!(!shown.iter().any(|(i, _)| matches!(i, Island::Ai | Island::Status)));
        }
    }

    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn media_and_apps_have_identical_edges_on_all_three_displays() {
        let sh = shared();
        for (w,h) in [(1920.,1080.), (1680.,1050.), (900.,1600.)] {
            let (mut ctx, mut st) = screen(w,h);
            st.track = Some(smooth_platform::media::Track {
                app: "player".into(), title: "A long track title".into(), artist: "Artist".into(),
                cover: None, playing: true, position: 1., duration: 120., at: std::time::Instant::now(),
                can_next: true, can_prev: true, can_seek: true, sources: 1,
            });
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                let bounds = |id| row.iter().find(|(i,_)| *i == id).unwrap().1;
                let (player, apps) = (bounds(Island::Pill), bounds(Island::Apps));
                assert_eq!((player.y, player.bottom()), (apps.y, apps.bottom()));
            }
        }
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
