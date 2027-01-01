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
        let ids: Vec<_> = std::iter::once(hwnd).chain(popups.iter().copied()).map(|h| WindowId { Value: h as u64 }).collect();
        let ids: IIterable<WindowId> = ids.into();
        self.session.cast::<IDisplayGraphicsCaptureSession>()?.SetWindowExclusionList(ids.as_raw(), &mut self.generation).ok()?;
        trace(&format!("session {hwnd} generation {} excludes {} menus", self.generation, popups.len() / 2));
        Ok(())
    }
    unsafe fn start(g: &gpu::Gpu, monitor: isize, hwnd: isize, layout: &mut Layout, tx: Sender<Event>) -> Result<Self> {
        let _ = g.ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&g.dev.cast::<IDXGIDevice>()?)?.cast()?;
        let factory = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = factory.CreateForMonitor(HMONITOR(monitor as _))?;
        let pool =
            Direct3D11CaptureFramePool::CreateFreeThreaded(&device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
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
        live.arrived =
            Some(live.pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
                if !queued.swap(true, Ordering::AcqRel) {
                    let _ = wake.send(Event::Frame);
                }
                Ok(())
            }))?);
        live.closed = Some(live.item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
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
    region: gpu::Region,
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
        let region = gpu::Region::new(&r.g, w, h, gpu::region_pad(pane.scale))?;
        Ok(Self { pane, chain, view: view.ok_or_else(Error::from_thread)?, region, bound: false })
    }
    unsafe fn draw(&mut self, r: &gpu::Renderer, src: &gpu::Source) -> Result<()> {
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
        let prepared = gpu::prep(r, &self.region, src, &geo, &look, false);
        gpu::glass_pass(r, &self.region, &prepared, &geo, &self.view);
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
            let g = gpu::Gpu::hardware()?;
            renderer = Some(gpu::Renderer::new(g, false).map_err(|s| Error::new(E_FAIL, s))?);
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
    let mut live = Capture::start(&r.g, monitor, hwnd, &mut panes, tx)?;
    if panes.panes.is_empty() {
        return Ok(true);
    }
    let mut excluded = panes.popups.clone();
    let size = live.item.Size()?;
    let src = gpu::Source::new(&r.g, size.Width as u32, size.Height as u32, None)?;
    let mut targets: Vec<Target> = vec![];
    let mut ready = false;
    let mut next = Some(Event::Layout(panes));
    loop {
        let event = match next.take() {
            Some(e) => e,
            None if !ready => rx.recv_timeout(Duration::from_secs(4)).map_err(|_| Error::new(E_FAIL, "No first frame"))?,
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
                    layout.apply_exclusion(|ids| live.exclude(hwnd, ids))?;
                    if layout.panes.is_empty() {
                        return Ok(true);
                    }
                    excluded = layout.popups;
                    ready = false;
                }
                let panes = layout.panes;
                targets.retain(|t| {
                    panes.iter().any(|p| p.brush == t.pane.brush && p.rect[2..] == t.pane.rect[2..] && p.scale == t.pane.scale)
                });
                for p in panes {
                    if let Some(t) = targets.iter_mut().find(|t| t.pane.brush == p.brush) {
                        if t.pane != p {
                            t.pane = p;
                            if ready {
                                t.draw(r, &src)?;
                            }
                        }
                    } else {
                        let mut t = Target::new(r, p)?;
                        if ready {
                            t.draw(r, &src)?;
                        }
                        targets.push(t);
                    }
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
                if size.Width != src.w as i32 || size.Height != src.h as i32 {
                    break;
                }
                let texture: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                texture.GetDesc(&mut desc);
                if desc.Width != src.w || desc.Height != src.h || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                    break;
                }
                let dirty: Vec<_> = frame.DirtyRegions().into_iter().flatten().collect();
                // A session reports global damage. Cull islands independently
                // before running the crop, blur pyramid and refraction passes.
                let touched = |t: &Target| {
                    let [x, y, w, h] = t.pane.rect;
                    let pad = t.region.pad as i32;
                    !ready
                        || dirty.is_empty()
                        || dirty.iter().any(|d| {
                            d.X < x + w + pad && d.X + d.Width > x - pad && d.Y < y + h + pad && d.Y + d.Height > y - pad
                        })
                };
                r.g.ctx.CopyResource(&src.tex, &texture);
                drop(texture);
                frame.Close()?;
                for t in &mut targets {
                    if touched(t) {
                        t.draw(r, &src)?;
                    }
                }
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
