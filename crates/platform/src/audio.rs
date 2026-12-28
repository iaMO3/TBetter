//! Volume, outputs, per-app volume, and the live levels behind the music animation.
#![allow(non_snake_case)] // for `IPolicyConfig`, whose names are not ours
use crate::util::{process_path, take};
use crate::Post;
use std::sync::OnceLock;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Program path, or empty for system sounds.
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    /// Id of the output in use; empty when there is none.
    pub device: String,
    pub devices: Vec<Device>,
    pub inputs: Vec<Device>,
    pub input: String,
    pub sessions: Vec<Session>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    /// An endpoint changed. Refresh properties as well as volume.
    Refresh,
    /// Only the default endpoint volume or mute state changed.
    VolumeChanged,
    Volume(f32),
    /// Change by hundredths.
    Step(i32),
    ToggleMute,
    Device(String),
    Session(String, f32),
    Wheel(Vec<String>, i32),
    ToggleMic,
    SessionMute(String, bool),
    /// Keep the per-app list fresh; only while someone is looking at it.
    Watch(bool),
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Listener(Sender<Cmd>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(Cmd::VolumeChanged);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, key: &PROPERTYKEY) -> Result<()> {
        if (key.fmtid == DEVPKEY_Device_FriendlyName.fmtid && key.pid == DEVPKEY_Device_FriendlyName.pid)
            || (key.fmtid == PKEY_AudioEndpoint_FormFactor.fmtid && key.pid == PKEY_AudioEndpoint_FormFactor.pid)
        {
            let _ = self.0.send(Cmd::Refresh);
        }
        Ok(())
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn devices(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

type Control = (bool, ISimpleAudioVolume, String);
fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            // An app can exit during enumeration. Keep the other sliders usable.
            let Ok(c) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            let Ok(state) = c.GetState() else { continue };
            if state == AudioSessionStateExpired { continue; }
            let exe = if c.IsSystemSoundsSession().0 == 0 {
                String::new()
            } else {
                let Some(path) = c.GetProcessId().ok().and_then(process_path) else { continue };
                path
            };
            let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
            out.push((state == AudioSessionStateActive, v, exe));
        }
        Ok(out)
    }
}
fn sessions(controls: Vec<Control>) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (playing, v, exe) in controls {
        if let Some(s) = out.iter_mut().find(|s| s.exe == exe) {
            s.playing |= playing;
            continue;
        }
        unsafe {
            out.push(Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing });
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

fn needs_sessions(cmd: &Cmd, watching: bool, route_changed: bool) -> bool {
    matches!(cmd, Cmd::Wheel(..) | Cmd::Session(..) | Cmd::SessionMute(..))
        || (watching && (route_changed || matches!(cmd, Cmd::Watch(true) | Cmd::Refresh | Cmd::Device(_))))
}

/// Runs until the sender is dropped.
pub fn start(post: Post<Sound>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        let Ok(e) = enumerator() else { return };
        let on_volume: IAudioEndpointVolumeCallback = Listener(own.clone()).into();
        let on_device: IMMNotificationClient = Listener(own.clone()).into();
        let notified = e.RegisterEndpointNotificationCallback(&on_device).is_ok();
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let mut last = Sound::default();
        let mut now = Sound::default();
        let mut inputs_dirty = true;
        let mut watch = false;
        let mut next = Cmd::Refresh;
        // Taken from the queue, but not yet its turn.
        let mut kept = None;
        loop {
            match &next {
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                _ => {}
            }
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            let route_changed = id != now.device;
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            let read_controls = needs_sessions(&next, watch, route_changed);
            let mut mixer = None;
            if let Some((d, v, _)) = &open {
                if read_controls {
                    // Reuse this one enumeration for the command and its readback.
                    mixer = controls(d).ok();
                }
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= 0.001, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = ((now * 100.0).round() + *n as f32) / 100.0;
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(x <= 0.001, std::ptr::null());
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Wheel(paths, steps) => {
                        for (_, s, path) in mixer.iter().flatten() {
                            if !path.is_empty() && paths.iter().any(|p|p.eq_ignore_ascii_case(path)) {
                                if let Ok(now) = s.GetMasterVolume() {
                                    let value=(now + *steps as f32 /100.).clamp(0.,1.);
                                    let _=s.SetMasterVolume(value, std::ptr::null());
                                    if *steps>0 {let _=s.SetMute(false,std::ptr::null());}
                                }
                            }
                        }
                    }
                    Cmd::ToggleMic => {
                        if let Ok(mic) = enumerator().and_then(|en|en.GetDefaultAudioEndpoint(eCapture, eCommunications))
                            .and_then(|d|d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)) {
                            if let Ok(muted)=mic.GetMute(){ let _=mic.SetMute(!muted.as_bool(),std::ptr::null()); }
                        }
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in mixer.iter().flatten().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in mixer.iter().flatten().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    _ => {}
                }
            }
            // Keep the last list available for the next panel opening. Endpoint
            // property stores can take far longer than a master volume change.
            if route_changed {
                now.device = id;
                now.sessions.clear();
            }
            if route_changed || matches!(next, Cmd::Refresh | Cmd::Device(_)) || !notified {
                if let Ok(outputs) = devices(&e, eRender) {
                    now.devices = outputs;
                }
                inputs_dirty = true;
            }
            if watch && inputs_dirty {
                if let Ok(inputs) = devices(&e, eCapture) {
                    now.inputs = inputs;
                    inputs_dirty = false;
                }
                now.input = e.GetDefaultAudioEndpoint(eCapture, eCommunications).and_then(|d| d.GetId()).map(take).unwrap_or_default();
            }
            if let Some((_, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if let Some(list) = mixer.filter(|_| watch) {
                    now.sessions = sessions(list);
                }
            } else {
                now.volume = 0.;
                now.muted = false;
                now.sessions.clear();
            }
            if now != last {
                last = now.clone();
                post(now.clone());
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Watch(true),
                    Err(_) => break,
                },
            };
            // A dragged slider sends many values; only the latest matters.
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::VolumeChanged) | (Cmd::Refresh, Cmd::Refresh) => {}
                    (Cmd::VolumeChanged, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
/// Two consecutive analysis windows, oldest first. Deliver both in one UI wake.
pub type Levels = [[f32; BANDS]; 2];
pub const STEP_MS: u64 = 33;
type LevelSink = Post<Levels>;
static LEVELS: OnceLock<Sender<Option<LevelSink>>> = OnceLock::new();

/// Use one worker across dock reveals. It stops capturing immediately on
/// hide and drops the stopped device after a short gap between reveals.
pub fn listen(post: LevelSink) {
    let tx = LEVELS.get_or_init(|| {
        let (tx, rx) = channel();
        crate::util::thread("levels", move || {
            let mut current = None;
            loop {
                if current.is_none() {
                    let Ok(next) = rx.recv() else { break };
                    current = next;
                }
                while let Ok(next) = rx.try_recv() { current = next; }
                let Some(post) = current.as_mut() else { continue };
                match capture(&rx, post) {
                    Ok(next) => current = next,
                    // A device may disappear. A stop or new listener interrupts the retry.
                    Err(_) => match rx.recv_timeout(Duration::from_millis(500)) {
                        Ok(next) => current = next,
                        Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    },
                }
            }
        });
        tx
    });
    let _ = tx.send(Some(post));
}

pub fn stop_listening() {
    if let Some(tx) = LEVELS.get() { let _ = tx.send(None); }
}

const N: usize = 1024;
fn capture(rx: &std::sync::mpsc::Receiver<Option<LevelSink>>, post: &mut LevelSink) -> Result<Option<LevelSink>> {
    unsafe {
        let devices = enumerator()?;
        let d = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let device_id = d.GetId().ok().map(take);
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None);
        CoTaskMemFree(Some(f as _));
        r?;
        // The shared mix is always 32-bit float.
        if bits != 32 || channels == 0 {
            return Err(Error::empty());
        }
        let cap: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let lag = (rate * STEP_MS as f32 / 1000.).round() as usize;
        let mut ring = vec![0f32; N + lag];
        let mut first = true;
        let mut spectrum = Spectrum::new();
        let mut at = 0;
        let mut out = [0f32; BANDS];
        let mut quiet = 0;
        loop {
            // Deliver the first level immediately on the usual 33 ms tick.
            // Thereafter read the previous and current windows from one capture.
            let wait = if first { STEP_MS } else { STEP_MS * 2 };
            match rx.recv_timeout(Duration::from_millis(wait)) {
                Ok(None) => {
                    if c.Stop().is_err() || c.Reset().is_err() { return Ok(None); }
                    first = true;
                    ring.fill(0.);
                    out.fill(0.);
                    quiet = 0;
                    at = 0;
                    let Ok(Some(next)) = rx.recv_timeout(Duration::from_millis(1200)) else {
                        return Ok(None);
                    };
                    // Never resume a previous output after a device switch.
                    let active = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)
                        .and_then(|d| d.GetId()).ok().map(take);
                    if active.is_none() || active != device_id || c.Start().is_err() {
                        return Ok(Some(next));
                    }
                    *post = next;
                    continue;
                }
                Ok(next) => {
                    let _ = c.Stop();
                    return Ok(next);
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let mut any = false;
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                // Preserve enough history for both full FFTs, even with large packets.
                let begin = (n as usize).saturating_sub(ring.len());
                let data = p as *const f32;
                for i in begin..n as usize {
                    ring[at] = if silent {
                        0.0
                    } else if channels == 2 {
                        (*data.add(i * 2) + *data.add(i * 2 + 1)) * 0.5
                    } else {
                        (0..channels).map(|k| *data.add(i * channels + k)).sum::<f32>() / channels as f32
                    };
                    at += 1;
                    if at == ring.len() { at = 0; }
                }
                any |= n > 0 && !silent;
                cap.ReleaseBuffer(n)?;
            }
            let mut pair = [out; 2];
            let current = (at + lag) % ring.len();
            for (i, start) in [at, current].into_iter().enumerate() {
                if first && i == 0 { continue; }
                let now = if any { spectrum.bands(&ring, start, rate) } else { [0.0; BANDS] };
                for (o, n) in out.iter_mut().zip(now) {
                    // Up at once, down gently.
                    *o = if n > *o { *o + (n - *o) * 0.65 } else { *o * 0.80 + n * 0.20 };
                }
                pair[i] = out;
            }
            if first { pair[0] = out; }
            first = false;
            quiet = if pair.iter().flatten().all(|v| *v < 0.01) { quiet + 1 } else { 0 };
            if quiet < 3 {
                post(pair);
            }
        }
    }
}

/// Reuse the FFT buffers and compute the Hann window just once per stream.
struct Spectrum {
    window: [f32; N],
    // One set of roots for each butterfly width, laid out in traversal order.
    roots: [(f32, f32); N],
    re: [f32; N],
    im: [f32; N],
}
impl Spectrum {
    fn new() -> Self {
        let window = std::array::from_fn(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos());
        let mut roots = [(0., 0.); N];
        let mut half = 1;
        while half < N {
            let (ws, wc) = (-std::f32::consts::PI / half as f32).sin_cos();
            let (mut cr, mut ci) = (1.0, 0.0);
            for root in &mut roots[half..half * 2] {
                *root = (cr, ci);
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
            half *= 2;
        }
        Self { window, roots, re: [0.; N], im: [0.; N] }
    }
    fn bands(&mut self, ring: &[f32], at: usize, rate: f32) -> [f32; BANDS] {
        // Window straight into FFT order instead of shuffling two buffers.
        for (i, &sample) in ring[at..].iter().chain(&ring[..at]).take(N).enumerate() {
            let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
            self.re[j] = sample * self.window[i];
        }
        self.im.fill(0.);
        fft(&mut self.re, &mut self.im, &self.roots);
        peaks(&self.re, &self.im, rate)
    }
}

fn peaks(re: &[f32], im: &[f32], rate: f32) -> [f32; BANDS] {
    const EDGES: [f32; BANDS + 1] = [50.0, 160.0, 400.0, 1000.0, 3000.0, 10000.0];
    std::array::from_fn(|b| {
        let i = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let (lo, hi) = (i(EDGES[b]), i(EDGES[b + 1]).max(i(EDGES[b]) + 1));
        let power = (lo..hi).map(|k| re[k] * re[k] + im[k] * im[k]).fold(0.0, f32::max);
        let peak = power.sqrt() / (N as f32 / 4.0);
        // Music gets quieter towards the treble; lift it so that all bars dance.
        let db = 20.0 * (peak * (1.0 + b as f32 * 0.9)).max(1e-6).log10();
        ((db + 52.0) / 46.0).clamp(0.0, 1.0)
    })
}
fn fft(re: &mut [f32; N], im: &mut [f32; N], roots: &[(f32, f32); N]) {
    let mut half = 1;
    while half < N {
        for (real, imag) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
            let (a, b) = real.split_at_mut(half);
            let (c, d) = imag.split_at_mut(half);
            for k in 0..half {
                let (cr, ci) = roots[half + k];
                let (tr, ti) = (b[k] * cr - d[k] * ci, b[k] * ci + d[k] * cr);
                b[k] = a[k] - tr;
                d[k] = c[k] - ti;
                a[k] += tr;
                c[k] += ti;
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn master_volume_does_not_reenumerate_session_controls() {
        for cmd in [Cmd::VolumeChanged, Cmd::Volume(0.5), Cmd::Step(2), Cmd::ToggleMute] {
            assert!(!needs_sessions(&cmd, false, false));
            assert!(!needs_sessions(&cmd, true, false));
        }
        assert!(!needs_sessions(&Cmd::Watch(false), false, false));
        assert!(!needs_sessions(&Cmd::Refresh, false, true));
        assert!(needs_sessions(&Cmd::Watch(true), true, false));
        assert!(needs_sessions(&Cmd::VolumeChanged, true, true));
        assert!(needs_sessions(&Cmd::Refresh, true, false));
        assert!(needs_sessions(&Cmd::Session("player".into(), 0.5), true, false));
        assert!(needs_sessions(&Cmd::Wheel(vec!["player".into()], 2), false, false));
    }

    #[test]
    #[ignore = "requires a Windows audio output"]
    fn levels_resume_after_quick_and_long_hides() {
        for delay in [100, 1500, 0] {
            let (tx, rx) = channel();
            listen(std::sync::Arc::new(move |v| { let _ = tx.send(v); }));
            let sample = rx.recv_timeout(Duration::from_secs(3));
            stop_listening();
            assert!(sample.unwrap().iter().flatten().all(|v| v.is_finite()));
            std::thread::sleep(Duration::from_millis(delay));
        }
    }

    #[test]
    fn consecutive_spectrum_windows_wrap_without_mixing() {
        let lag = (48 * STEP_MS) as usize;
        let mut ring = vec![0.; N + lag];
        let mut spectrum = Spectrum::new();
        for start in [0, 512, lag + N - 1] {
            let len = ring.len();
            for i in 0..N {
                let x = std::f32::consts::TAU * i as f32 / 48000.;
                ring[(start + i) % len] = (90. * x).sin() * 0.5;
                ring[(start + lag + i) % len] = (6000. * x).sin() * 0.5;
            }
            let low = spectrum.bands(&ring, start, 48000.);
            let high = spectrum.bands(&ring, (start + lag) % len, 48000.);
            assert!(low[0] > 0.8 && low[4] < 0.01 && high[4] > 0.8 && high[0] < 0.01);
        }
    }

    #[test]
    fn a_tone_lights_up_its_band() {
        let mut spectrum = Spectrum::new();
        for (hz, band) in [(90.0, 0), (250.0, 1), (700.0, 2), (2000.0, 3), (6000.0, 4)] {
            let ring: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.5).collect();
            let b = spectrum.bands(&ring, 0, 48000.0);
            let top = (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert_eq!(top, band, "{hz} Hz: {b:?}");
        }
        assert_eq!(spectrum.bands(&[0.0; N], 0, 48000.0), [0.0; BANDS]);
    }
}
