#![allow(non_snake_case)] // Windows Runtime ABI declarations
//! TBetter integration of the RustyFiles GPU shader. See LICENSE-RustyFiles.
mod gpu;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How dark it is AT the outline, 0 to 1 (black).
    pub opacity: f32,
    /// How far the shadow is moved down.
    pub dy: f32,
    /// How far it reaches outside the (moved) outline before it is gone.
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassEffects {
    /// Per-edge rim/border intensity `[left, top, right, bottom]` in `0.0..=1.0` (default `[1.0; 4]`; `[0.0; 4]` = completely borderless).
    pub rim_edges: [f32; 4],
    /// Optional window-local clip rectangle `[x0, y0, x1, y1]` in device px (`None` = unclipped; `x1 <= x0` clips everything out).
    pub clip_rect: Option<[f32; 4]>,
    /// Overall opacity multiplier in 0.0..=1.0 (default 1.0, leaving existing glass unchanged).
    pub opacity: f32,
    /// Acrylic frosted-blur intensity in `0.0..=1.0` (default `0.0`: regular HyperGlass unchanged; `1.0`: deep creamy Acrylic blur,
    /// muted saturation, smoky/frost tint, and subtle micro-grain for `Style::Blur`, issue 1065).
    pub acrylic: f32,
    /// Underlying `Style::Blur` Acrylic bar blend in `0.0..=1.0` (default `0.0`: disabled, bit-for-bit unchanged).
    /// Set on floating Dock islands above `Style::Blur` so their glass refracts and inherits the excluded Blur bar's frosted tone (issue 1065).
    pub blur_under: f32,
    /// Tone of the underlying `Style::Blur` bar in `0.0..=1.0` (`1.0` = dark Acrylic, `0.0` = light Acrylic; default `0.0`).
    /// Canonicalized to `0.0` when `blur_under == 0.0` so `Presented` equality never triggers redundant redraws.
    pub blur_under_dark: f32,
}

impl Default for GlassEffects {
    fn default() -> Self {
        Self { rim_edges: [1.0; 4], clip_rect: None, opacity: 1.0, acrylic: 0.0, blur_under: 0.0, blur_under_dark: 0.0 }
    }
}

pub const MAX_LENSES: usize = 8;

/// What the user can set about the look of the glass, each from 0 to 100 (values outside are cut to that, a value that is not a number
/// is the default). Each one moves a few numbers of the optical model; the default is the look the app shipped with, so a setting that
/// is not touched changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookParams {
    /// The blur: 0 is clear glass, 100 a deviation of 20 CSS px (the default is 10.35 px).
    pub frost: f32,
    /// How much of the theme's tone lies over the picture and, in the dark theme, how much it is dimmed: 0 none, 100 about twice the
    /// default.
    pub tint: f32,
    /// The thickness of the rim: 0 no bending at the edges, 100 one and a half times the default.
    pub refraction: f32,
    /// 0 keeps the picture's own colours, 100 makes them three times as strong.
    pub saturation: f32,
}

impl LookParams {
    /// The shipped look.
    pub const DEFAULT: LookParams = LookParams { frost: 52.0, tint: 50.0, refraction: 67.0, saturation: 62.0 };

    /// The same with every value in 0..=100 (a value that is not a number becomes the default one).
    pub fn clamped(self) -> LookParams {
        let c = |v: f32, d: f32| if v.is_nan() { d } else { v.clamp(0.0, 100.0) };
        LookParams {
            frost: c(self.frost, Self::DEFAULT.frost),
            tint: c(self.tint, Self::DEFAULT.tint),
            refraction: c(self.refraction, Self::DEFAULT.refraction),
            saturation: c(self.saturation, Self::DEFAULT.saturation),
        }
    }
}
/// Windows.Graphics.Capture.IDisplayGraphicsCaptureSession (Windows 11 24H2). Slot 6: `UINT64 SetWindowExclusionList(IIterable<WindowId>)`,
/// slot 7: `IVectorView<WindowId> GetWindowExclusionList()`.
#[windows::core::interface("bb91f61b-218a-587d-8580-2701a74c0525")]
unsafe trait IDisplayGraphicsCaptureSession: windows::core::IUnknown {
    fn GetIids(&self, count: *mut u32, iids: *mut *mut windows::core::GUID) -> windows::core::HRESULT;
    fn GetRuntimeClassName(&self, name: *mut *mut c_void) -> windows::core::HRESULT;
    fn GetTrustLevel(&self, level: *mut i32) -> windows::core::HRESULT;
    fn SetWindowExclusionList(&self, windows: *mut c_void, result: *mut u64) -> windows::core::HRESULT;
    fn GetWindowExclusionList(&self, result: *mut *mut c_void) -> windows::core::HRESULT;
}

/// Windows.Graphics.Capture.IDirect3D11CaptureFrame3. Slot 6: `UINT64 get_ConfigurationIteration()`.
#[windows::core::interface("71616dc8-fea5-5741-a3d8-591acc39a9ee")]
unsafe trait IDirect3D11CaptureFrame3: windows::core::IUnknown {
    fn GetIids(&self, count: *mut u32, iids: *mut *mut windows::core::GUID) -> windows::core::HRESULT;
    fn GetRuntimeClassName(&self, name: *mut *mut c_void) -> windows::core::HRESULT;
    fn GetTrustLevel(&self, level: *mut i32) -> windows::core::HRESULT;
    fn ConfigurationIteration(&self, result: *mut u64) -> windows::core::HRESULT;
}
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::Duration,
};
use windows::{
    core::{Error, IInspectable, Interface, Result, HSTRING},
    Foundation::{TimeSpan, TypedEventHandler},
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Security::Authorization::AppCapabilityAccess::{AppCapability, AppCapabilityAccessStatus},
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, *},
            Gdi::HMONITOR,
        },
        System::WinRT::{
            Composition::ICompositorInterop,
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
        },
    },
    UI::{
        Composition::{CompositionSurfaceBrush, Compositor},
        WindowId,
    },
};
use windows_collections::IIterable;

#[derive(Clone, PartialEq)]
pub struct Pane {
    pub brush: CompositionSurfaceBrush,
    pub rect: [i32; 4],
    pub radius: f32,
    pub scale: f32,
    pub dark: bool,
    pub tint: f32,
    pub strength: u8,
    pub border: u8,
}
enum Event {
    Frame,
    Closed,
    Layout(Layout),
    Stop,
}

#[derive(Default, Clone, PartialEq)]
struct Layout {
    panes: Vec<Pane>,
    // Native menu windows and the passive TBetter plates beneath them.
    popups: Vec<isize>,
}

impl Layout {
    // The shell appends one pane and two HWNDs per popup after the dock
    // panes. Losing permission for another process must not break the dock.
    fn apply_exclusion(&mut self, mut apply: impl FnMut(&[isize]) -> Result<()>) -> Result<()> {
        if let Err(error) = apply(&self.popups) {
            if self.popups.is_empty() {
                return Err(error);
            }
            trace(&format!("Native window exclusion unavailable, using menu compositor: {error}"));
            self.panes.truncate(self.panes.len().saturating_sub(self.popups.len() / 2));
            self.popups.clear();
            if !self.panes.is_empty() {
                apply(&[])?;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Driver {
    last: Layout,
    worker: Option<std::thread::JoinHandle<()>>,
    send: Option<Sender<Event>>,
}
impl Driver {
    pub fn update(&mut self, monitor: isize, hwnd: isize, panes: Vec<Pane>) {
        self.update_with_menus(monitor, hwnd, panes, Vec::new());
    }
    pub fn active(&self) -> bool {
        !self.last.panes.is_empty() && self.worker.as_ref().is_some_and(|w| !w.is_finished())
    }
    pub fn update_with_menus(&mut self, monitor: isize, hwnd: isize, panes: Vec<Pane>, popups: Vec<isize>) {
        let layout = Layout { panes, popups };
        if self.last == layout {
            return;
        }
        self.last = layout.clone();
        if let Some(tx) = &self.send {
            if tx.send(Event::Layout(layout.clone())).is_ok() {
                return;
            }
        }
        if layout.panes.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        let notify = tx.clone();
        if let Ok(worker) = std::thread::Builder::new().name("Frosted Glass".into()).spawn(move || unsafe {
            if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                let res = run(monitor, hwnd, layout, rx, notify);
                if let Err(e) = res {
                    trace(&format!("monitor {monitor} fallback {e}"));
                }
                RoUninitialize();
            }
        }) {
            self.worker = Some(worker);
            self.send = Some(tx);
        }
    }
}
impl Drop for Driver {
    fn drop(&mut self) {
        if let Some(tx) = self.send.take() {
            let _ = tx.send(Event::Stop);
        }
    }
}

fn trace(line: &str) {
    if let Some(path) = std::env::var_os("TBETTER_FROST_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
}
struct Capture {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    item: GraphicsCaptureItem,
    arrived: Option<i64>,
    closed: Option<i64>,
    generation: u64,
    queued: Arc<AtomicBool>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        if let Some(t) = self.arrived {
            let _ = self.pool.RemoveFrameArrived(t);
        }
        if let Some(t) = self.closed {
            let _ = self.item.RemoveClosed(t);
        }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Capture {
    // Exclusion applies only to this private session. Never sample menu text
    // or a glass plate into its own background, even for a single queued frame.
    unsafe fn exclude(&mut self, hwnd: isize, popups: &[isize]) -> Result<()> {
        let ids: Vec<_> =
            std::iter::once(hwnd).chain(popups.iter().copied()).map(|h| WindowId { Value: h as u64 }).collect();
        let ids: IIterable<WindowId> = ids.into();
        self.session
            .cast::<IDisplayGraphicsCaptureSession>()?
            .SetWindowExclusionList(ids.as_raw(), &mut self.generation)
            .ok()?;
        trace(&format!("session {hwnd} generation {} excludes {} menus", self.generation, popups.len() / 2));
        Ok(())
    }
    unsafe fn start(g: &gpu::Gpu, monitor: isize, hwnd: isize, layout: &mut Layout, tx: Sender<Event>) -> Result<Self> {
        let _ = g.ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&g.dev.cast::<IDXGIDevice>()?)?.cast()?;
        let factory = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = factory.CreateForMonitor(HMONITOR(monitor as _))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            item.Size()?,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        let queued = Arc::new(AtomicBool::new(false));
        let mut live = Self { pool, session, item, arrived: None, closed: None, generation: 0, queued: queued.clone() };
        live.session.SetIsBorderRequired(false)?;
        live.session.SetIsCursorCaptureEnabled(false)?;
        if live.session.IsBorderRequired()? || live.session.IsCursorCaptureEnabled()? {
            return Err(Error::new(E_FAIL, "Capture options unavailable"));
        }
        let _ = live.session.SetMinUpdateInterval(TimeSpan { Duration: 166667 });
        let _ = live.session.SetDirtyRegionMode(GraphicsCaptureDirtyRegionMode::ReportOnly);
        layout.apply_exclusion(|ids| live.exclude(hwnd, ids))?;
        if layout.panes.is_empty() {
            return Ok(live);
        }
        let wake = tx.clone();
        live.arrived = Some(live.pool.FrameArrived(
            &TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
                if !queued.swap(true, Ordering::AcqRel) {
                    let _ = wake.send(Event::Frame);
                }
                Ok(())
            }),
        )?);
        live.closed =
            Some(live.item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                let _ = tx.send(Event::Closed);
                Ok(())
            }))?);
        live.session.StartCapture()?;
        Ok(live)
    }
}

struct Target {
    pane: Pane,
    chain: IDXGISwapChain1,
    view: ID3D11RenderTargetView,
    region: Option<gpu::Region>,
    dirty: bool,
    bound: bool,
}
impl Drop for Target {
    fn drop(&mut self) {
        if self.bound {
            let _ = self.pane.brush.SetSurface(None);
        }
    }
}
impl Target {
    unsafe fn new(r: &gpu::Renderer, pane: Pane) -> Result<Self> {
        let [_, _, w, h] = pane.rect;
        let (w, h) = (w as u32, h as u32);
        let factory: IDXGIFactory2 = r.g.dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            Scaling: DXGI_SCALING_STRETCH,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let chain = factory.CreateSwapChainForComposition(&r.g.dev, &desc, None)?;
        let buffer: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut view = None;
        r.g.dev.CreateRenderTargetView(&buffer, None, Some(&mut view))?;

        Ok(Self { pane, chain, view: view.ok_or_else(Error::from_thread)?, region: None, dirty: true, bound: false })
    }
    unsafe fn draw(
        &mut self,
        r: &gpu::Renderer,
        src: &gpu::Source,
        shared: Option<(&gpu::Region, i32, i32)>,
    ) -> Result<()> {
        let p = &self.pane;
        let [x, y, w, h] = p.rect;
        let geo = gpu::Geometry {
            w: w as _,
            h: h as _,
            origin: (x, y),
            scale: p.scale,
            radius_px: p.radius,
            cut_corners: false,
            shape: None,
            shadow: None,
            notch_ear: None,
        };
        let config = LookParams {
            tint: ((p.tint - 0.3) / 0.65 * 100.).clamp(0., 100.),
            refraction: p.strength as f32,
            ..LookParams::DEFAULT
        };
        let mut look = gpu::Look::regular(p.dark, &config).sized(w.min(h) as f32 / p.scale);
        look.rim *= p.border as f32 * 0.01;
        if let Some((region, left, top)) = shared {
            let mut prepared = gpu::reuse(region, src, &geo, &look);
            prepared.pane_offset(x - left, y - top);
            gpu::glass_pass(r, region, &prepared, &geo, &self.view);
        } else {
            let region = ensure_region(&mut self.region, r, w, h, gpu::region_pad(p.scale))?;
            let prepared = gpu::prep(r, region, src, &geo, &look, false);
            gpu::glass_pass(r, region, &prepared, &geo, &self.view);
        }
        self.dirty = false;
        self.chain.Present(0, DXGI_PRESENT(0)).ok()?;
        if !self.bound {
            let c: Compositor = p.brush.Compositor()?;
            let surface = c.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&self.chain)?;
            p.brush.SetSurface(&surface)?;
            self.bound = true;
            trace(&format!("presented {x} {y} {w}x{h}"));
        }
        Ok(())
    }
}

// Neighboring islands need overlapping samples for blur and refraction. Build
// one full-resolution pyramid per strip, keeping each pane's own lens and swap chain.
unsafe fn ensure_region<'a>(
    slot: &'a mut Option<gpu::Region>,
    r: &gpu::Renderer,
    w: i32,
    h: i32,
    pad: u32,
) -> Result<&'a gpu::Region> {
    let size = gpu::region_size(w as u32, h as u32, pad);
    if !slot.as_ref().is_some_and(|v| (v.w, v.h) == size && v.pad == pad) {
        *slot = Some(gpu::Region::new(&r.g, w as u32, h as u32, pad)?);
    }
    Ok(slot.as_ref().unwrap())
}

fn strip_rect(rects: impl Iterator<Item = [i32; 4]>, scale: f32) -> Option<[i32; 4]> {
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    let mut count = 0;
    let mut covered = 0;
    for [x, y, w, h] in rects {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x + w);
        bottom = bottom.max(y + h);
        count += 1;
        covered += w;
    }
    if count < 2
        || bottom - top > (96. * scale) as i32
        || right - left > covered + (160. * scale) as i32
        || right - left > 15000
    {
        return None;
    }
    Some([left, top, right - left, bottom - top])
}

unsafe fn draw_pending(
    r: &gpu::Renderer,
    src: &gpu::Source,
    targets: &mut [Target],
    strip: &mut Option<gpu::Region>,
) -> Result<()> {
    let Some(first) = targets.iter().find(|t| t.dirty) else { return Ok(()) };
    // The constant buffer and immediate context must be owned by one batch
    // from shader binding until unbind. Never hold this lock waiting for capture.
    static DRAW: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _batch = DRAW.lock().unwrap_or_else(|e| e.into_inner());
    let scale = first.pane.scale;
    let eligible = |t: &Target| t.pane.scale == scale && t.pane.rect[3] <= (96. * scale) as i32;
    let area = strip_rect(targets.iter().filter(|t| eligible(t)).map(|t| t.pane.rect), scale);
    let shared = if let Some([x, y, w, h]) = area.filter(|_| targets.iter().any(|t| t.dirty && eligible(t))) {
        let region = ensure_region(strip, r, w, h, gpu::region_pad(scale))?;
        let geo = gpu::Geometry {
            w: w as _,
            h: h as _,
            origin: (x, y),
            scale,
            radius_px: 0.,
            cut_corners: false,
            shape: None,
            shadow: None,
            notch_ear: None,
        };
        let look = gpu::Look::regular(true, &LookParams::DEFAULT);
        gpu::prep(r, region, src, &geo, &look, false);
        Some((region, x, y))
    } else {
        if area.is_none() {
            *strip = None;
        }
        None
    };
    for t in targets.iter_mut().filter(|t| t.dirty) {
        let region = shared.filter(|_| eligible(t));
        if region.is_some() {
            t.region = None;
        }
        t.draw(r, src, region)?;
    }
    Ok(())
}

// Capture sessions and swap chains stay per monitor. All run on the same
// hardware adapter, so reuse the D3D device, shader objects and driver caches.
// A weak reference releases the device after the last warm session expires.
unsafe fn shared_renderer() -> Result<Arc<gpu::Renderer>> {
    use std::sync::{Mutex, Weak};
    static CACHE: Mutex<Weak<gpu::Renderer>> = Mutex::new(Weak::new());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = cache.upgrade() {
        if r.g.dev.GetDeviceRemovedReason().is_ok() {
            return Ok(r);
        }
    }
    let g = gpu::Gpu::hardware()?;
    let _ = g.ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    let renderer = Arc::new(gpu::Renderer::new(g, false).map_err(|s| Error::new(E_FAIL, s))?);
    *cache = Arc::downgrade(&renderer);
    Ok(renderer)
}

unsafe fn run(monitor: isize, hwnd: isize, panes: Layout, rx: Receiver<Event>, tx: Sender<Event>) -> Result<()> {
    let access = AppCapability::Create(&HSTRING::from("graphicsCaptureWithoutBorder"))?.CheckAccess()?;
    if access != AppCapabilityAccessStatus::Allowed {
        return Err(Error::new(E_FAIL, format!("borderless capture unavailable {}", access.0)));
    }
    // Keep the device briefly across an auto-hide cycle. No capture, frame
    // pool or monitor texture survives while the islands are hidden.
    let mut renderer = None;
    let mut pending = panes;
    loop {
        if renderer.is_none() {
            renderer = Some(shared_renderer()?);
        }
        if !visible(renderer.as_ref().unwrap(), monitor, hwnd, pending, &rx, tx.clone())? {
            return Ok(());
        }
        trace(&format!("monitor {monitor} released capture"));
        loop {
            let event = if renderer.is_some() {
                match rx.recv_timeout(Duration::from_secs(6)) {
                    Ok(e) => e,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        renderer = None;
                        continue;
                    }
                    Err(_) => return Ok(()),
                }
            } else {
                match rx.recv() {
                    Ok(e) => e,
                    Err(_) => return Ok(()),
                }
            };
            match event {
                Event::Layout(next) if !next.panes.is_empty() => {
                    pending = next;
                    break;
                }
                Event::Stop => return Ok(()),
                _ => {}
            }
        }
    }
}

unsafe fn visible(
    r: &gpu::Renderer,
    monitor: isize,
    hwnd: isize,
    mut panes: Layout,
    rx: &Receiver<Event>,
    tx: Sender<Event>,
) -> Result<bool> {
    let mut live = Capture::start(&r.g, monitor, hwnd, &mut panes, tx.clone())?;
    let mut retried = false;
    let diagnostic = std::env::var_os("TBETTER_FROST_LOG").is_some();
    let mut samples = 0u64;
    if panes.panes.is_empty() {
        return Ok(true);
    }
    let mut excluded = panes.popups.clone();
    let size = live.item.Size()?;
    let expected = size;
    let mut strip = None;
    // Always return the frame to Windows before presenting. Some drivers
    // stop delivering updates if even one capture buffer is held between events.
    let source = gpu::Source::new(&r.g, size.Width as u32, size.Height as u32, None)?;
    let mut targets: Vec<Target> = vec![];
    let mut ready = false;
    let mut next = Some(Event::Layout(panes));
    loop {
        let event = match next.take() {
            Some(e) => e,
            None if !ready => {
                match rx.recv_timeout(Duration::from_millis(if retried { 3000 } else { 750 })) {
                    Ok(ev) => ev,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) if !retried => {
                        // A host can close while Windows is applying the new
                        // exclusion list. Restart only this stalled session.
                        retried = true;
                        trace(&format!("monitor {monitor} refresh session"));
                        let mut next_layout = Layout {
                            panes: targets.iter().map(|t| t.pane.clone()).collect(),
                            popups: excluded.clone(),
                        };
                        live = Capture::start(&r.g, monitor, hwnd, &mut next_layout, tx.clone())?;
                        excluded = next_layout.popups.clone();
                        Event::Layout(next_layout)
                    }
                    _ => return Err(Error::new(E_FAIL, "No first frame")),
                }
            }
            None => match rx.recv() {
                Ok(e) => e,
                Err(_) => break,
            },
        };
        match event {
            Event::Stop | Event::Closed => break,
            Event::Layout(mut layout) => {
                if layout.panes.is_empty() {
                    return Ok(true);
                }
                if layout.popups != excluded {
                    retried = false;
                    layout.apply_exclusion(|ids| live.exclude(hwnd, ids))?;
                    if layout.panes.is_empty() {
                        return Ok(true);
                    }
                    excluded = layout.popups;
                    ready = false;
                }
                let panes = layout.panes;
                targets.retain(|t| {
                    panes
                        .iter()
                        .any(|p| p.brush == t.pane.brush && p.rect[2..] == t.pane.rect[2..] && p.scale == t.pane.scale)
                });
                for p in panes {
                    if let Some(t) = targets.iter_mut().find(|t| t.pane.brush == p.brush) {
                        if t.pane != p {
                            t.pane = p;
                            t.dirty = true;
                        }
                    } else {
                        let t = Target::new(r, p)?;
                        targets.push(t);
                    }
                }
                if ready {
                    draw_pending(r, &source, &mut targets, &mut strip)?;
                }
            }
            Event::Frame => {
                live.queued.store(false, Ordering::Release);
                let Ok(frame) = live.pool.TryGetNextFrame() else { continue };
                let mut generation = 0;
                frame.cast::<IDirect3D11CaptureFrame3>()?.ConfigurationIteration(&mut generation).ok()?;
                if generation < live.generation {
                    frame.Close()?;
                    continue;
                }
                let size = frame.ContentSize()?;
                if size.Width != expected.Width || size.Height != expected.Height {
                    break;
                }
                let texture: ID3D11Texture2D =
                    frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                texture.GetDesc(&mut desc);
                if desc.Width != expected.Width as u32
                    || desc.Height != expected.Height as u32
                    || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
                {
                    break;
                }
                let dirty: Vec<_> = frame.DirtyRegions().into_iter().flatten().collect();
                // A session reports global damage. Cull islands independently
                // before running the crop, blur pyramid and refraction passes.
                let touched = |t: &Target| {
                    let [x, y, w, h] = t.pane.rect;
                    let pad = gpu::region_pad(t.pane.scale) as i32;
                    !ready
                        || dirty.is_empty()
                        || dirty.iter().any(|d| {
                            d.X < x + w + pad
                                && d.X + d.Width > x - pad
                                && d.Y < y + h + pad
                                && d.Y + d.Height > y - pad
                        })
                };
                for t in &mut targets {
                    t.dirty |= touched(t);
                }
                r.g.ctx.CopyResource(&source.tex, &texture);
                drop(texture);
                frame.Close()?;
                draw_pending(r, &source, &mut targets, &mut strip)?;
                if diagnostic {
                    samples += 1;
                    if samples % 180 == 0 {
                        trace(&format!("live {monitor} frames {samples} panes {}", targets.len()));
                    }
                }
                retried = false;
                ready = true;
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod probe {
    use super::*;
    #[test]
    fn strip_handles_offset_islands_and_keeps_panels_independent() {
        assert_eq!(strip_rect([[35, 100, 52, 33], [93, 97, 129, 36]].into_iter(), 1.), Some([35, 97, 187, 36]));
        assert_eq!(strip_rect([[10, 0, 80, 36], [120, 810, 200, 36]].into_iter(), 1.), None);
        assert_eq!(strip_rect([[10, 0, 80, 36], [1500, 0, 80, 36]].into_iter(), 1.), None);
    }

    #[test]
    fn denied_menu_only_session_never_samples_the_popup() {
        let mut layout = Layout { panes: vec![], popups: vec![12, 13] };
        layout.apply_exclusion(|_| Err(Error::new(E_FAIL, "denied"))).unwrap();
        assert!(layout.popups.is_empty() && layout.panes.is_empty());
        assert!(layout.apply_exclusion(|_| Err(Error::new(E_FAIL, "denied"))).is_err());
    }
    #[test]
    #[ignore]
    fn check_access() {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
        }
        let a = AppCapability::Create(&HSTRING::from("graphicsCaptureWithoutBorder")).unwrap().CheckAccess().unwrap();
        println!("Graphics capture status {}, allowed {}", a.0, a == AppCapabilityAccessStatus::Allowed);
        unsafe {
            RoUninitialize();
        }
    }
}
