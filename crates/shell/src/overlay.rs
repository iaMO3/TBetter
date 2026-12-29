//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::config::{Edge, Hide, Island};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if st.cfg.bar.floating_panels {
        None
    } else {
        panel_owner(w)
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// Last Settings top centre, in desktop pixels. Never applied to other panels.
    pub settings_at: Option<(i32, i32)>,
    pub moving_settings: bool,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    Bar(Island),
}

/// A detached compositor page. Only one Start menu can be open at a time.
/// The visual bounds cover all screens, while the painted texture is menu-sized.
#[derive(Default)]
pub struct StartCache {
    pub page: Option<Surface>,
    pub bounds: (f32, f32),
    pub enabled: bool,
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    strip: Option<Strip>,
    edge_fill: Option<smooth_platform::wins::EdgeFill>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    flight_until: Option<Instant>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    vanished: bool,
    hide_at: Option<Instant>,
    deferred: u32,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            strip: None,
            edge_fill: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            flight_until: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            vanished: false,
            hide_at: None,
            deferred: 0,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        for (s, _) in &mut self.leaving { s.home_key = None; }
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.bar_on(self.m.id).edge == Edge::Top, height);
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.bar_on(self.m.id).edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
    }

    pub fn warm_start(&self, st: &State, motion: Motion, cache: &mut StartCache) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let (w, h) = views::size(st, &self.gfx.shared, self.ctx, &What::Start);
        let r = layout::popover(st, self.ctx, rect(0., 0., 0., 0.), (w,h));
        if let Some(s) = &cache.page {
            if s.rect.w == r.w && s.rect.h == r.h && s.home_key == views::start::home_key(st, self.scale) {
                return;
            }
        }
        cache.page = None;
        let anchor = (0.5, if st.bar_on(self.m.id).edge == Edge::Bottom { 1. } else { 0. });
        cache.page = Surface::new(&cx, &self.style, cache.bounds, &What::Start, r, anchor).ok();
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32, cache: &mut StartCache) -> Result<()> {
        // While hidden, animate the live thumbnail separately. Repaint the islands once on reveal.
        use crate::views::topic;
        if self.side == Side::Gone && !self.bar.is_empty() && self.pop.is_none() && self.sheet.is_none()
            && self.menu.is_none() && self.tip.is_none() && self.cargo.is_none() && self.leaving.is_empty()
            && self.target.is_none() && self.bar.iter().all(|(_, s)| matches!(s.what, What::Island(_)))
            && [&shown.panel, &shown.menu, &shown.tip, &shown.picker].iter().all(|p| p.as_ref().is_none_or(|p| p.monitor != self.m.id))
            && shown.cargo.is_none() && shown.held.is_none()
            && dirty & topic::WALL == 0
            && (dirty & topic::VIEW == 0 || shown.panel.as_ref().is_none_or(|p| p.what == What::Start)) {
            // Visibility is resolved before refresh. Accumulate hidden content updates until reveal.
            // Thumbnail flight and cleanup still run on their own compositor timelines.
            self.deferred |= dirty;
            return Ok(());
        }
        let dirty = dirty | std::mem::take(&mut self.deferred);
        // step_aside already updated each carrier and the input mask. An
        // isolated slide needs no paint or layout, unless the pill was moved.
        if dirty == topic::VISIBILITY && !self.unseen && !self.alone && !self.bar.is_empty()
            && self.side != Side::Pill && self.pop.is_none() && self.sheet.is_none() && self.menu.is_none()
            && self.tip.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        // A floating Start menu changes only the mark. Leave the bar's layout
        // and composition properties intact if the bar has no pending edits.
        let opening_start = panel.as_ref().is_some_and(|p| p.what == What::Start) && self.pop.is_none();
        let closing_start = panel.is_none() && self.pop.as_ref().is_some_and(|s| s.what == What::Start);
        let editing_start = panel.as_ref().is_some_and(|p| p.what == What::Start)
            && self.pop.as_ref().is_some_and(|s| s.what == What::Start);
        let only_start = dirty & !(topic::VIEW | topic::EDIT | topic::SEARCH | topic::LIBRARY | topic::VISIBILITY) == 0 && self.side == Side::Here
            && (opening_start || closing_start || editing_start) && st.cfg.bar.floating_panels
            && grown.is_none() && !self.bar.is_empty() && !self.unseen && shown.held.is_none()
            && self.bar.iter().all(|(_, s)| matches!(s.what, What::Island(_)));
        let mut places = if only_start {
            Vec::new()
        } else {
            layout::islands(st, &sh, &mut self.ctx, grown)
        };
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.bar_on(self.m.id).edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = if only_start {
            if let Some((_, apps)) = self.bar.iter_mut().find(|(i, _)| *i == Island::Apps) {
                apps.page.turn(&cx, !closing_start)?;
            }
            Vec::new()
        } else {
            std::mem::take(&mut self.bar)
        };
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    if matches!(s.what, What::Island(_)) != matches!(what, What::Island(_)) {
                        s.glass.edge_glow(if opens { 100 } else { st.cfg.look.dock_glow })?;
                    }
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    if matches!(what, What::Island(_)) {
                        s.glass.edge_glow(st.cfg.look.dock_glow)?;
                    }
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = self.bar.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1.rect);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) => match shown.settings_at {
                    Some((x, y)) if (self.m.x..self.m.x + self.m.w).contains(&x) && (self.m.y..self.m.y + self.m.h).contains(&y) => {
                        let (x, y) = ((x - self.m.x) as f32 / self.scale, (y - self.m.y) as f32 / self.scale);
                        layout::settings_at(cx.ctx, x, y)
                    }
                    _ => layout::middle(cx.ctx, s),
                },
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if st.cfg.bar.floating_panels && panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = (matches!(p.what, What::Menu(_)) && s.what != p.what)
                        || (shown.moving_settings && matches!(p.what, What::Settings(_)));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let start = cache.enabled && p.what == What::Start && st.cfg.bar.floating_panels;
                    let ready = if start {
                        cache.page.take().filter(|s| s.rect.w == r.w && s.rect.h == r.h
                            && s.home_key.is_some() && s.home_key == views::start::home_key(st, self.scale))
                    } else { None };
                    let s = if let Some(mut ready) = ready {
                        ready.reuse_start(&cx, r, anchor)?;
                        ready
                    } else {
                        Surface::new(&cx, &self.style, if start { cache.bounds } else { size }, &p.what, r, anchor)?
                    };
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = match p.what {
                        What::Switcher => motion.popover().mul_f32(0.6),
                        What::Start => motion.popover().mul_f32(0.75),
                        _ => motion.popover(),
                    };
                    if !(shown.moving_settings && matches!(p.what, What::Settings(_))) {
                        s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let mut s = slot.take().unwrap();
                    if shown.moving_settings && matches!(s.what, What::Settings(_)) {
                        self.panels.Children()?.Remove(&s.glass.root)?;
                        continue;
                    }
                    if s.home_key.is_some() {
                        s.page.hover(&cx, None)?;
                        s.page.focus(&cx, &What::Start, None)?;
                    }
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.bar_on(self.m.id).edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
        } else {
            self.thumbs_at = Some(Instant::now() + if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover() });
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    /// Reposition the existing composition visual without laying out the controls.
    pub fn move_settings(&mut self, st: &State, motion: Motion, r: Rect) -> bool {
        if let Some(Ok(())) = self.with(st, motion, Slot::Sheet, |cx, s| {
            s.update(cx, &s.what.clone(), r, 0, None)
        }) {
            self.mask(st);
            true
        } else {
            false
        }
    }

    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if (self.side != Side::Here || self.edge_fill.is_some()) && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.bar_on(self.m.id).edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect);
        for r in resting {
            let r = px(self.to_the_edge(st, r), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h, st.cfg.bar.corner_radius) * k) as i32));
        }
        if v != self.region {
            if win::region(self.input, &v) || win::region(self.input, &v) {
                self.region = v;
            }
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, r: Rect) -> Rect {
        match st.bar_on(self.m.id).edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        // Keep the panel above its neighbours without allocating three
        // temporary lists on every pointer move.
        let bar = |expanded: bool| self.bar.iter()
            .filter(move |(i, surface)| self.side.shows(*i) && matches!(surface.what, What::Island(_)) != expanded)
            .map(|(i, _)| Slot::Bar(*i));
        let mut slots = [Slot::Menu, Slot::Sheet, Slot::Pop].into_iter().chain(bar(true)).chain(bar(false));
        slots.find_map(|s| {
            let f = self.surface(s)?;
            let below = || matches!(f.what, What::Island(_)).then(|| self.to_the_edge(st, f.rect)).filter(|e| e.contains(x, y)).map(|_| (x - f.rect.x, f.rect.h / 2.0));
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &smooth_platform::audio::Levels, time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.bar_on(self.m.id).edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // Always-hidden docks slide together. There is no stagger to measure.
        if st.bar_on(self.m.id).hide == Hide::Always {
            let (slide, fade) = motion.dock_reveal();
            let mut longest = Duration::ZERO;
            for (i, c) in &self.carriers {
                if let Some(on) = which(*i) {
                    let _ = c.slide(dy, on, slide, fade);
                    if !on { longest = fade; }
                }
            }
            return longest;
        }
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            if self.alone != alone {
                // Switching between a centered pill and the full dock needs layout.
                self.deferred |= views::topic::PILL;
                self.unseen |= !was.shows(Island::Pill);
            }
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            let delay = if st.bar_on(self.m.id).hide == Hide::Always { Duration::ZERO } else { Duration::from_millis(60) };
            self.hide_at = Some(Instant::now() + time + delay);
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    pub fn sync_edge(&mut self, st: &State, allowed: bool) {
        let was = self.edge_fill.is_some();
        let on = allowed && st.cfg.general.replace_taskbar && st.bar_on(self.m.id).edge == Edge::Bottom
            && st.bar_on(self.m.id).hide == Hide::Always;
        smooth_platform::wins::EdgeFill::sync(&mut self.edge_fill, self.input, &self.m, on);
        if was != self.edge_fill.is_some() { self.mask(st); }
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.bar_on(self.m.id).edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.bar_on(self.m.id).edge == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill(self.m.id) != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&mut self, gone: bool) {
        if std::mem::replace(&mut self.vanished, gone) != gone {
            win::visible(self.input, !gone);
        }
    }

    pub fn window_motion(&mut self, app: &str, window: isize, frame: Rect, opening: bool) {
        if self.kept_off { return; }
        let Some(bar) = self.surface(Slot::Bar(Island::Apps)) else { return };
        let button = bar.page.out.spots.iter().find(|s| s.pic.as_deref() == Some(app));
        let target = button.map_or_else(|| bar.rect.center(32.,32.), |b| b.r.offset(bar.rect.x, bar.rect.y));
        let icon = px(target, self.scale);
        let local = frame.offset(-(self.m.x as f32), -(self.m.y as f32));
        if let Some(until) = self.thumbs.fly(window, local, icon, opening) {
            self.flight_until = Some(until);
            if self.side == Side::Gone {
                let hide = self.hide_at.unwrap_or(until).max(until);
                self.wake();
                self.hide_at = Some(hide);
            }
        }
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant, cache: &mut StartCache) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        for (mut s, c) in self.leaving.extract_if(.., |(s, _)| {
            soon(s.tick(now));
            !s.glass.leaving()
        }) {
            if let Some(c) = c {
                let _ = self.bars.Children().and_then(|k| k.Remove(&c.visual));
            } else if self.panels.Children().and_then(|k| k.Remove(&s.glass.root)).is_ok()
                && cache.enabled && s.clean_start() {
                cache.page = Some(s);
            }
        }
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        if self.flight_until.is_some_and(|until| now >= until) {
            self.thumbs.end_flight();
            self.flight_until = None;
        }
        soon(self.flight_until);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.end_flight();
        self.thumbs.clear();
        self.edge_fill = None;
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a desktop session with DWM"]
    fn compositor_window_motion_on_connected_displays() -> Result<()> {
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::Win32::System::WinRT::*;
        let _queue = unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?
        };
        let gfx = smooth_compose::Gfx::new()?;
        // Equal-DPI layers share only pixels. Redrawing one or using a
        // different scale must not overwrite the other monitor's image.
        let bitmap = Bitmap::new(8, 8, vec![255; 8 * 8 * 4]);
        let (a, b, c) = (gfx.layer()?, gfx.layer()?, gfx.layer()?);
        for layer in [&a, &b] { layer.icon(&bitmap, 26., 26., 2., 1.)?; }
        assert_ne!(a.visual, b.visual);
        assert_eq!(a.brush().Surface()?, b.brush().Surface()?);
        let original = b.brush().Surface()?;
        a.paint(26., 26., 2., |_| {})?;
        assert_ne!(a.brush().Surface()?, original);
        c.icon(&bitmap, 26., 26., 3., 1.)?;
        assert_ne!(c.brush().Surface()?, original);
        assert_eq!(b.brush().Surface()?, original);

        let wave = smooth_compose::parts::Wave::new(&gfx, rect(0., 0., 26., 18.), smooth_core::color::rgb(0xffffff))?;
        for levels in [[0.1, 0.3, 0.5, 0.7, 0.8], [0.2; 5], [0.2; 5], [0.; 5]] {
            wave.set(&[levels, [0.4; 5]], Duration::from_millis(60), Duration::from_millis(smooth_platform::audio::STEP_MS))?;
        }
        win::register()?;
        let monitors = smooth_platform::util::monitors();
        assert!(!monitors.is_empty());
        for m in monitors {
            let (target, input) = win::pair(m.x, m.y, m.w, m.h)?;
            let glass = smooth_compose::Glass::new(&gfx, (m.w as f32, m.h as f32))?;
            for level in [100, 50, 0, 100] {
                glass.edge_glow(level)?;
            }
            let style = GlassStyle::new(&gfx, Backdrop::Live, m.scale, 1.)?;
            let palette = smooth_core::color::Palette::new(true, smooth_core::color::rgb(0x5080ff), 0.72);
            glass.style(&style, &palette)?;
            // The hover over a whole island follows the glass, even if
            // changing the slider leaves the rectangle exactly the same.
            let look = smooth_platform::util::SystemLook {
                dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None,
            };
            let mut st = State::new(Default::default(), look);
            st.track = Some(smooth_platform::media::Track {
                app: "Player".into(), title: "Now playing".into(), artist: "Artist".into(), cover: None,
                playing: true, position: 0., duration: 120., at: Instant::now(),
                can_next: true, can_prev: true, can_seek: true, sources: 1,
            });
            let ctx = Ctx { apps: 0, monitor: m.id, w: m.w as f32 / m.scale, h: m.h as f32 / m.scale };
            let layer = gfx.layer()?;
            for island in [Island::Pill, Island::Cpu] {
                let (w, h) = views::bar::size(&st, &gfx.shared, ctx, island);
                let area = px(rect(0., 0., w, h), m.scale);
                let frame = Frame::new(&gfx, (area.w, area.h), 0., palette.glow)?;
                let sprite: CompositionSpriteShape = frame.visual.Shapes()?.GetAt(0)?.cast()?;
                let geo: CompositionRoundedRectangleGeometry = sprite.Geometry()?.cast()?;
                for radius in [9., 0., 14., 23., 9.] {
                    st.cfg.bar.corner_radius = radius;
                    let mut hover = None;
                    layer.paint(w, h, m.scale, |p| {
                        let mut ui = crate::ui::Ui::new(p, &st, ctx);
                        views::bar::draw(&mut ui, island);
                        hover = ui.out.spots[0].glow;
                    })?;
                    let expected = views::radius(&What::Island(island), h, radius);
                    assert_eq!(hover, Some(expected));
                    frame.go(area, hover.unwrap() * m.scale, None, Duration::ZERO)?;
                    let q = geo.CornerRadius()?;
                    let physical = (expected * m.scale).min(area.w / 2.).min(area.h / 2.);
                    assert_eq!((q.X, q.Y), (physical, physical));
                }
            }
            let carrier = Carrier::new(&gfx, &glass)?;
            let (slide, fade) = Motion::default().dock_reveal();
            carrier.stow()?;
            for show in [true, false, true] {
                carrier.slide(76. * m.scale, show, slide, fade)?;
            }
            let source = unsafe {
                CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP,
                    m.x+50, m.y+50, 640, 480, None, None, None, None)?
            };
            let mut t = Thumbs::new(target);
            for opening in [false, true] {
                let until = t.fly(source.0 as isize, rect(50.,50.,640.,480.), rect(100.,m.h as f32-45.,32.,32.), opening);
                assert!(until.is_some(), "DWM animation on {}x{}, opening={opening}", m.w, m.h);
                t.end_flight();
            }
            println!("DWM animation OK on {}x{}",m.w,m.h);
            drop(t);
            win::destroy(source.0 as isize);
            win::destroy(input);
            win::destroy(target);
        }
        Ok(())
    }

    #[test]
    fn corners_follow_the_slider_only_on_bar_islands() {
        for island in Island::ALL {
            let what = What::Island(*island);
            assert_eq!(views::radius(&what, 40., 0.), 0.);
            assert_eq!(views::radius(&what, 40., 14.), 14.);
            assert_eq!(views::radius(&what, 40., 23.), 20.);
        }
        assert_eq!(views::radius(&What::Start, 400., 0.), 22.);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
