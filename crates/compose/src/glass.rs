//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use tbetter_motion::{Animated, Spring};
use tbetter_shapes::color::{Color, Palette};
use tbetter_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

// Width and peak opacity, from the outer halo to the specular line.
pub const RIM_LAYERS: [(f32, f32); 5] = [(12.0, 0.04), (7.0, 0.08), (4.0, 0.14), (2.0, 0.22), (1.0, 1.0)];

pub fn rim_stops(p: &Palette, opacity: f32) -> [(f32, Color); 4] {
    if let Some(edge) = p.edge {
        return [0., 0.34, 0.67, 1.].map(|at| (at, if opacity == 1. { edge } else { edge.alpha(0.) }));
    }
    let color = if opacity == 1.0 { p.rim.0 } else { p.accent.alpha(opacity) };
    [(0.0, 1.0), (0.34, 0.35), (0.67, 0.19), (1.0, 0.82)].map(|(at, light)| (at, color.alpha(color.a * light)))
}

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub(crate) struct Gradients {
    palette: Palette,
    tint: CompositionLinearGradientBrush,
    rims: Vec<CompositionLinearGradientBrush>,
}

impl Gradients {
    fn new(c: &Compositor, p: &Palette) -> Result<Self> {
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;

        let mut rims = Vec::with_capacity(RIM_LAYERS.len());
        for (_, opacity) in RIM_LAYERS {
            let rim = c.CreateLinearGradientBrush()?;
            rim.SetStartPoint(Vector2 { X: 0.2, Y: 0.0 })?;
            rim.SetEndPoint(Vector2 { X: 0.8, Y: 1.0 })?;
            for (at, stop) in rim_stops(p, opacity) {
                rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(stop))?)?;
            }
            rims.push(rim);
        }
        Ok(Self { palette: *p, tint, rims })
    }
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    /// None at all, if nobody wants one.
    shadow: Option<CompositionNineGridBrush>,
    shadow_reach: f32,
    /// How far it falls, and which way.
    shadow_drop: (f32, f32),
}

impl GlassStyle {
    /// `round`: 1 for a shadow of round corners, 0 for one of square ones. `way`: where it falls, `(0, 1)` is down.
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, (strength, round): (f32, f32), way: (f32, f32)) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale * round).round());
        let key = (reach.to_bits(), corner.to_bits(), strength.to_bits());
        let make = || -> Result<CompositionNineGridBrush> {
            if let Some((_, shadow)) = gfx.shadow.borrow().as_ref().filter(|(k, _)| *k == key) {
                return Ok(shadow.clone());
            }
            let inset = reach + corner;
            let n = (inset * 2.0) as u32 + 2;
            let px = shadow_pixels(n, reach, corner, strength);
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, px))?;
            layer.stretch()?;
            let nine = gfx.compositor.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(layer.brush())?;
            *gfx.shadow.borrow_mut() = Some((key, nine.clone()));
            Ok(nine)
        };
        let shadow = if strength > 0.0 { Some(make()?) } else { None };
        let drop = (reach * 0.18).round();
        Ok(GlassStyle { backdrop, shadow, shadow_reach: reach, shadow_drop: (way.0 * drop, way.1 * drop) })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    gpu_surface: RefCell<Option<(SpriteVisual, CompositionSurfaceBrush, bool, f32, u8)>>,
    tint: SpriteVisual,
    /// Hardly a trace of white, and only while the glass is drawn anew.
    veil: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    bare: Cell<bool>,
    lifted: Cell<(f32, f32)>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    lens: RefCell<Option<(ContainerVisual, f32)>>,
    sharp_source: RefCell<Option<SpriteVisual>>,
    rim_strength: Cell<f32>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint, veil) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        veil.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 1, R: 255, G: 255, B: 255 })?)?;
        veil.SetOpacity(0.0)?;
        for v in [&backdrop, &tint, &veil] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0))"))?)?;
        // Share the animated outline so the soft halo follows every corner during a resize.
        for (width, _) in RIM_LAYERS {
            let shape = c.CreateSpriteShapeWithGeometry(&line)?;
            shape.SetStrokeThickness(width)?;
            rim.Shapes()?.Append(&shape)?;
        }

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            gpu_surface: RefCell::new(None),
            tint,
            veil,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            bare: Cell::new(false),
            lifted: Cell::new((0.0, 0.0)),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            lens: RefCell::new(None),
            sharp_source: RefCell::new(None),
            rim_strength: Cell::new(1.),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        if let Some((sprite, ..)) = self.gpu_surface.take() {
            self.tint.Parent()?.Children()?.Remove(&sprite)?;
        }
        if let Some(old) = self.sharp_source.take() {
            self.tint.Parent()?.Children()?.Remove(&old)?;
        }
        if let Some((old, _)) = self.lens.take() {
            self.tint.Parent()?.Children()?.Remove(&old)?;
        }
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        // Gradients use relative coordinates. Only the geometry and live backdrop
        // are local to each visual, so the same stops work at every size and DPI.
        let mut cache = self.gfx.gradients.borrow_mut();
        if cache.as_ref().is_none_or(|g| g.palette != *p) {
            *cache = Some(Gradients::new(c, p)?);
        }
        let gradients = cache.as_ref().unwrap();
        self.tint.SetBrush(&gradients.tint)?;
        let shapes = self.rim.Shapes()?;
        for (index, rim) in gradients.rims.iter().enumerate() {
            let shape = shapes.GetAt(index as u32)?.cast::<CompositionSpriteShape>()?;
            shape.SetStrokeBrush(rim)?;
            shape.SetStrokeThickness(if p.edge.is_some() { 2. } else { RIM_LAYERS[index].0 })?;
        }
        drop(cache);

        let Some(shadow) = &s.shadow else { return self.shadow.SetBrush(None::<&CompositionBrush>) };
        self.shadow.SetBrush(shadow)?;
        let (r, (dx, dy)) = (s.shadow_reach, s.shadow_drop);
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {}, g.py - g.h * g.ay - {}, 0)", r - dx, r - dy)))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    /// Install only after the complete graph is accepted. Older compositors
    /// keep their regular host backdrop if an optional effect is unavailable.
    pub fn refract(&self, sigma: f32) -> Result<()> {
        let c = &self.gfx.compositor;
        let red = CompositionEffectSourceParameter::Create(h!("red"))?;
        let cyan = CompositionEffectSourceParameter::Create(h!("cyan"))?;
        let split = Effect::prism(red.cast()?, cyan.cast()?, sigma)?;
        let fx = Effect::saturation(split.cast()?, 1.85);
        let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
        let behind = c.CreateHostBackdropBrush()?;
        brush.SetSourceParameter(h!("red"), &behind)?;
        brush.SetSourceParameter(h!("cyan"), &behind)?;
        self.backdrop.SetBrush(&brush)
    }

    /// A live frosted center with a sharper, inward-refracting rim.
    /// Use DWM's backdrop rather than capturing each monitor in a worker.
    pub fn frosted_glass(&self, strength: u8, scale: f32, dark: bool, tint: f32) -> Result<()> {
        self.frosted_material(strength, scale, dark, tint, false)
    }

    pub fn frosted_material(&self, strength: u8, scale: f32, dark: bool, tint: f32, menu: bool) -> Result<()> {
        use crate::optics::*;
        let c = &self.gfx.compositor;
        let behind = c.CreateHostBackdropBrush()?;
        let frost = |sigma: f32| -> Result<CompositionEffectBrush> {
            let input = CompositionEffectSourceParameter::Create(h!("scene"))?;
            let soft = Effect::blur(input.cast()?, sigma * scale);
            let fx = Effect::glass_grade(soft.cast()?, SATURATION);
            let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
            brush.SetSourceParameter(h!("scene"), &behind)?;
            Ok(brush)
        };
        let (alpha, rgb) = film(tint, dark);
        // Classic menus supply the foreground color through the native popup.
        let film = c.CreateColorBrushWithColor(windows::UI::Color {
            A: (255. * if menu { alpha.min(0.18) } else { alpha }).round() as u8,
            R: (rgb >> 16) as u8, G: (rgb >> 8) as u8, B: rgb as u8,
        })?;
        self.backdrop.SetBrush(&frost(FROST)?)?;
        self.tint.SetBrush(&film)?;

        // A pale key light from the top left, a weaker reflected light
        // opposite it and a narrow dark line just inside the contour.
        let shapes = self.rim.Shapes()?;
        for (i, (width, gain)) in [(11., 0.025), (6., 0.048), (3., 0.08), (2., 0.03), (1., 1.)].into_iter().enumerate() {
            let shape = shapes.GetAt(i as u32)?.cast::<CompositionSpriteShape>()?;
            shape.SetStrokeThickness((width * scale).max(1.))?;
            let gradient = c.CreateLinearGradientBrush()?;
            gradient.SetStartPoint(Vector2 { X: 0., Y: 0. })?;
            gradient.SetEndPoint(Vector2 { X: 1., Y: 1. })?;
            for step in 0..=4 {
                let t = step as f32 / 4.;
                let light = rim_light((t - 0.75) * std::f32::consts::PI);
                let (color, opacity) = if i == 3 { (0, gain * (1. - light)) } else { (255, gain * light) };
                let pixel = windows::UI::Color { A: (255. * opacity).round() as u8, R: color, G: color, B: color };
                gradient.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(t, pixel)?)?;
            }
            shape.SetStrokeBrush(&gradient)?;
        }
        {
            // The surface is transparent until the GPU presents its first frame.
            // DWM remains live during startup, device loss or unavailable capture.
            let sprite = c.CreateSpriteVisual()?;
            let surface = c.CreateSurfaceBrush()?;
            surface.SetStretch(CompositionStretch::Fill)?;
            sprite.SetBrush(&surface)?;
            sprite.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            sprite.StartAnimation(h!("Size"), &self.expr(h!("Vector2(Max(g.w, 1), Max(g.h, 1))"))?)?;
            self.tint.Parent()?.Children()?.InsertAbove(&sprite, &self.tint)?;
            self.gpu_surface.replace(Some((sprite, surface, dark, tint, strength)));
        }
        if menu && strength > 0 {
            self.frosted_rim(strength, scale, &frost(FROST * EDGE_FROST)?)?;
        }
        Ok(())
    }

    /// Windows Composition does not support the D2D displacement-map effect.
    /// Approximate the shader's ray path with affine spans along each normal.
    /// The compositor evaluates the size expressions during a resize or morph.
    fn frosted_rim(&self, strength: u8, scale: f32, sharp: &CompositionEffectBrush) -> Result<()> {
        use crate::optics::*;
        let c = &self.gfx.compositor;
        let size = self.expr(h!("Vector2(Max(g.w, 1), Max(g.h, 1))"))?;
        let pos = self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let source = c.CreateSpriteVisual()?;
        source.SetBrush(sharp)?;
        source.StartAnimation(h!("Size"), &size)?;
        source.StartAnimation(h!("Offset"), &pos)?;
        let sample = c.CreateVisualSurface()?;
        sample.SetSourceVisual(&source)?;
        sample.StartAnimation(h!("SourceSize"), &size)?;
        let layer = c.CreateContainerVisual()?;
        layer.StartAnimation(h!("Offset"), &pos)?;
        layer.StartAnimation(h!("Size"), &size)?;
        let props = layer.Properties()?;
        props.InsertScalar(h!("band"), 0.)?;
        let band = format!(
            "Min({}, Min(g.w, g.h) * (Min(g.w, g.h) < {} ? 0.333333 : 0.421))",
            MAX_BEZEL * scale, 160. * scale
        );
        props.StartAnimation(h!("band"), &self.expr(&HSTRING::from(band))?)?;
        let expr = |code: String| -> Result<ExpressionAnimation> {
            let animation = self.expr(&HSTRING::from(code))?;
            animation.SetReferenceParameter(h!("lens"), &props)?;
            Ok(animation)
        };
        // Nonuniform sampling puts the shortest span at the steepest part
        // of the quartic. Only cover the narrow edge, never the whole panel.
        let knots = [0., 0.065, 0.18, 0.36, 0.62, 0.86];
        for span in knots.windows(2).rev() {
            let (a, b) = (span[0], span[1]);
            let from = a + shift(a, strength);
            let to = b + shift(b, strength);
            let slope = (to - from) / (b - a);
            // Near a turning point the mapping flattens. Bound magnification
            // so a weak refraction setting never creates a singular transform.
            let zoom = slope.signum() / slope.abs().max(0.12);
            for (vertical, far) in [(false, false), (false, true), (true, false), (true, true)] {
                let (axis, across) = if vertical { ("g.w", "g.h") } else { ("g.h", "g.w") };
                let vector = |x: String, y: String, triple: bool| {
                    let (x, y) = if vertical { (x, y) } else { (y, x) };
                    if triple { format!("Vector3({x}, {y}, 0)") } else { format!("Vector2({x}, {y})") }
                };
                let strip = c.CreateSpriteVisual()?;
                let along = if far { format!("{axis} - {} * lens.band", b) } else { format!("{} * lens.band", a) };
                let inset = format!("{} * lens.band", a);
                let width = format!("Max(0, {across} - {} * lens.band)", 2. * a);
                strip.StartAnimation(h!("Offset"), &expr(vector(along, inset, true))?)?;
                strip.StartAnimation(h!("Size"), &expr(vector(format!("{} * lens.band + 0.3", b-a), width, false))?)?;
                let texture = c.CreateSurfaceBrushWithSurface(&sample)?;
                texture.SetStretch(CompositionStretch::None)?;
                texture.SetHorizontalAlignmentRatio(0.)?;
                texture.SetVerticalAlignmentRatio(0.)?;
                texture.SetScale(if vertical { Vector2 { X: zoom, Y: 1. } } else { Vector2 { X: 1., Y: zoom } })?;
                let offset = if far {
                    format!("({axis} - {} * lens.band) * ({})", to, -zoom)
                } else {
                    format!("({}) * lens.band", -from * zoom)
                };
                texture.StartAnimation(h!("Offset"), &expr(vector(offset, format!("(-{}) * lens.band", a), false))?)?;
                strip.SetBrush(&texture)?;
                let t = (a + b) * 0.5;
                let edge = 1. - t * t * (3. - 2. * t);
                strip.SetOpacity(edge * 0.94)?;
                layer.Children()?.InsertAtTop(&strip)?;
            }
        }
        let amount = (strength as f32 / 20.).min(1.);
        layer.SetOpacity(amount)?;
        let children = self.tint.Parent()?.Children()?;
        children.InsertBelow(&source, &self.backdrop)?;
        if let Err(e) = children.InsertBelow(&layer, &self.tint) {
            let _ = children.Remove(&source);
            return Err(e);
        }
        self.sharp_source.replace(Some(source));
        self.lens.replace(Some((layer, amount)));
        Ok(())
    }

    /// One optical finish for the dock and native popups. Reuse the live
    /// backdrop and the animated outline, including while an island expands.
    pub fn liquid(&self, strength: u8, scale: f32, dark: bool, menu_opacity: Option<u8>) -> Result<()> {
        use windows::UI::Color as Pixel;
        let c = &self.gfx.compositor;
        let amount = strength.min(100) as f32 / 100.;
        if amount > 0. {
            let _ = self.refract(10. * amount * scale);
        }
        let gradient = |start: Vector2, end: Vector2, stops: &[(f32, u32, f32)]| -> Result<CompositionLinearGradientBrush> {
            let brush = c.CreateLinearGradientBrush()?;
            brush.SetStartPoint(start)?;
            brush.SetEndPoint(end)?;
            let colors = brush.ColorStops()?;
            for &(at, rgb, opacity) in stops {
                let color = Pixel { A: (opacity * 255.).round() as u8, R: (rgb >> 16) as u8, G: (rgb >> 8) as u8, B: rgb as u8 };
                colors.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, color)?)?;
            }
            Ok(brush)
        };
        let top = Vector2 { X: 0.1, Y: 0. };
        let bottom = Vector2 { X: 0.87, Y: 1. };
        // Keep the center neutral and let chromatic highlights gather at the corners.
        let tint = if dark { [0x05172b, 0x030c19, 0x09101e] } else { [0xdeedff, 0xe9f3ff, 0xf6efff] };
        // Windows already supplies the menu surface at the requested opacity.
        let opacity = menu_opacity.map_or(0.63 - 0.22 * amount, |_| 0.22);
        self.tint.SetBrush(&gradient(top, bottom, &[
            (0., tint[0], opacity * 0.94), (0.56, tint[1], opacity), (1., tint[2], opacity * 0.91),
        ])?)?;
        let shapes = self.rim.Shapes()?;
        let beams = [
            (0., 0x7bd8ff, 0.52), (0.065, 0x134eb8, 0.12), (0.19, 0x00030b, 0.62),
            (0.34, 0x147dc4, 0.11), (0.54, 0x050911, 0.65), (0.68, 0xcb307b, 0.20),
            (0.80, 0xf6a044, 0.42), (0.91, 0x050b1c, 0.66), (1., 0x4ccfff, 0.54),
        ];
        for (index, (width, gain)) in [(13., 0.23), (7., 0.45), (3.5, 0.72), (1.8, 0.90)].into_iter().enumerate() {
            let shape = shapes.GetAt(index as u32)?.cast::<CompositionSpriteShape>()?;
            let offset = index as f32 * 0.07;
            let stops = beams.map(|(at, rgb, a)| (at, rgb, amount * gain * a));
            shape.SetStrokeBrush(&gradient(Vector2 { X: offset, Y: 0.04 }, Vector2 { X: 1., Y: 0.86 - offset }, &stops)?)?;
            shape.SetStrokeThickness(width * scale)?;
        }
        let rim = shapes.GetAt(4)?.cast::<CompositionSpriteShape>()?;
        rim.SetStrokeThickness(scale.max(1.))?;
        rim.SetStrokeBrush(&gradient(top, bottom, &[
            (0., 0xd5f2ff, 0.71), (0.19, 0x879aa5, 0.25), (0.55, 0xadc1d3, 0.31),
            (0.8, 0xf8dfbb, 0.44), (1., 0xd4efff, 0.64),
        ])?)?;
        if amount > 0. {
            // Magnify the live visual at the lip, then ease back to 1:1.
            // Only the edge is resampled. Text and icons live above this layer.
            self.lens_edge(amount, scale)?;
        }
        Ok(())
    }

    fn lens_edge(&self, amount: f32, scale: f32) -> Result<()> {
        let c = &self.gfx.compositor;
        let sample = c.CreateVisualSurface()?;
        sample.SetSourceVisual(&self.backdrop)?;
        let size = self.expr(h!("Vector2(Max(g.w, 1), Max(g.h, 1))"))?;
        sample.StartAnimation(h!("SourceSize"), &size)?;
        let layer = c.CreateContainerVisual()?;
        layer.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        let center = self.expr(h!("Vector2(g.w * 0.5, g.h * 0.5)"))?;
        // Keep the normal backdrop in the center. A 9 px inset used to
        // square off 9 px corners and leave a hard box around every icon.
        for (inset, zoom) in [(0., 1.12), (1., 1.045), (2.25, 1.012), (3.5, 1.)] {
            let strip = c.CreateSpriteVisual()?;
            strip.StartAnimation(h!("Size"), &size)?;
            if zoom == 1. {
                strip.SetBrush(&self.backdrop.Brush()?)?;
            } else {
                let texture = c.CreateSurfaceBrushWithSurface(&sample)?;
                texture.SetStretch(CompositionStretch::Fill)?;
                texture.StartAnimation(h!("CenterPoint"), &center)?;
                texture.SetScale(Vector2 { X: zoom, Y: zoom })?;
                strip.SetBrush(&texture)?;
            }
            if inset > 0. {
                let d = inset * scale;
                let geo = c.CreateRoundedRectangleGeometry()?;
                geo.SetOffset(Vector2 { X: d, Y: d })?;
                geo.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", 2. * d)))?)?;
                geo.StartAnimation(h!("CornerRadius"), &self.expr(&HSTRING::from(format!("Vector2(Max(g.r - {d}, g.r * 0.5), Max(g.r - {d}, g.r * 0.5))")))?)?;
                strip.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
            }
            layer.Children()?.InsertAtTop(&strip)?;
        }
        layer.SetOpacity(amount * 0.62)?;
        self.tint.Parent()?.Children()?.InsertBelow(&layer, &self.tint)?;
        self.lens.replace(Some((layer, amount * 0.62)));
        Ok(())
    }

    pub fn edge_glow(&self, percent: u8) -> Result<()> {
        let strength = percent.min(100) as f32 / 100.;
        self.rim_strength.set(strength);
        if !self.bare.get() {
            self.rim.SetOpacity(strength)?;
        }
        Ok(())
    }

    /// When Start grows from a dock island it borrows the same lens. Dim
    /// both the sampled lip and the outline, keeping the live center intact.
    pub fn panel_edge(&self, percent: u8, start: bool) -> Result<()> {
        self.edge_glow(percent)?;
        if let Some((layer, original)) = self.lens.borrow().as_ref() {
            layer.SetOpacity(if self.bare.get() { 0. } else if start { original * self.rim_strength.get() } else { *original })?;
        }
        Ok(())
    }
    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Put what has arrived where it belongs once more. A spring that runs while the screen is off can get
    /// stuck on its way, and nothing tells.
    pub fn settle(&self) -> Result<()> {
        let now = Instant::now();
        for (a, name) in self.values.borrow_mut().iter_mut().zip(NAMES) {
            if a.settled(now) {
                let to = a.target();
                drive(&self.gfx.compositor, &self.props, name, a, to, None, now)?;
            }
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn gpu_surface(&self) -> Option<(CompositionSurfaceBrush, bool, f32, u8, u8)> {
        if !self.visible() || self.bare.get() { return None; }
        let state = self.gpu_surface.borrow();
        let (_, brush, dark, tint, strength) = state.as_ref()?;
        Some((brush.clone(), *dark, *tint, *strength, (self.rim_strength.get() * 100.).round() as u8))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Have all of it drawn again for a moment. Windows keeps the blur it has until something in front of
    /// it changes, even one that was made while other glass was open.
    pub fn freshen(&self) -> Result<()> {
        fade(&self.veil, Some(1.0), 0.0, Duration::from_millis(1500), Duration::ZERO)
    }
    /// Only what is in it can be seen, because it lies on glass that is there for several.
    pub fn bare(&self, on: bool, time: Duration) -> Result<()> {
        if self.bare.replace(on) == on {
            return Ok(());
        }
        let parts: [Visual; 3] = [self.shadow.cast()?, self.backdrop.cast()?, self.tint.cast()?];
        parts.iter().try_for_each(|v| fade(v, None, if on { 0.0 } else { 1.0 }, time, Duration::ZERO))?;
        if let Some((sprite, ..)) = self.gpu_surface.borrow().as_ref() {
            fade(sprite, None, if on { 0. } else { 1. }, time, Duration::ZERO)?;
        }
        if let Some(source) = self.sharp_source.borrow().as_ref() {
            fade(source, None, if on { 0. } else { 1. }, time, Duration::ZERO)?;
        }
        if let Some((layer, original)) = self.lens.borrow().as_ref() {
            fade(layer, None, if on { 0. } else { *original }, time, Duration::ZERO)?;
        }
        fade(&self.rim, None, if on { 0. } else { self.rim_strength.get() }, time, Duration::ZERO)
    }
    /// It ends where windows begin, so it throws no shadow on them.
    pub fn flat(&self) -> Result<()> {
        self.shadow.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by so many pixels; none to lie down again.
    pub fn lift(&self, by: (f32, f32), on: Option<Spring>) -> Result<()> {
        let was = self.lifted.replace(by);
        if was.0 != by.0 {
            go(&self.root, h!("Offset.X"), None, by.0, on, Duration::ZERO)?;
        }
        if was.1 != by.1 {
            go(&self.root, h!("Offset.Y"), None, by.1, on, Duration::ZERO)?;
        }
        Ok(())
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time.mul_f32(0.72), Duration::ZERO)?;
        zoom(&self.root, Some(0.84), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.fade_out(time)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Appear in place. On its way out it turns around where it is.
    pub fn fade_in(&self, time: Duration) -> Result<()> {
        let from = (!self.leaving()).then_some(0.0);
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, from, 1.0, time, Duration::ZERO)
    }
    pub fn fade_out(&self, time: Duration) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(ease, v, from, to, time, delay)
}
/// Stays in sight for most of the time, for what should be seen leaving.
pub fn fade_late(v: &impl Interface, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(|c| c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.85, Y: 1.0 }), v, None, to, time, delay)
}
fn fade_by(ease: impl Fn(&Compositor) -> Result<CubicBezierEasingFunction>, v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    go_at(o, name, from, to, on, after, None)
}
/// The same with a speed of its own to set out with.
pub fn go_at(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration, speed: Option<f32>) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if let Some(v) = speed {
        a.SetInitialVelocity(v)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
