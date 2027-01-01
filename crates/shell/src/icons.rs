//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use tbetter_platform::image::Pixels;
use tbetter_platform::{apps, image, vault, wins};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Are they seen on a light ground? Some apps have another picture for it.
pub static LIGHT: AtomicBool = AtomicBool::new(false);

/// Do full squares get round corners?
pub static ROUND: AtomicBool = AtomicBool::new(false);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    // Windows cannot look into the pictures that were copied.
    let ours = |p, max| vault::ours(p).then(|| image::decode(&vault::read(p).ok()?, max).ok()).flatten();
    if let Some(p) = key.strip_prefix("preview:") {
        return ours(p, 256).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(BIG) {
        let big = crate::jobs::BIG;
        return ours(p, big).or_else(|| image::load(p, big).ok()).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let round = |p| if ROUND.load(Relaxed) { image::round_off(p) } else { p };
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, SIZE.load(Relaxed).max(96) as u32).ok().map(round);
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| matches!(ext.as_str(), "exe" | "lnk") && !apps::has_icon(key)).and_then(wins::icon);
    let app = || apps::icon(key, SIZE.load(Relaxed), LIGHT.load(Relaxed));
    own.or_else(app).or_else(|| apps::sender_icon(key)).or_else(|| window.and_then(wins::icon)).map(round)
}

/// All apps uses small, square-bounded thumbnails. Keep them separate from
/// the high-resolution taskbar/search cache, which is trimmed on panel close.
pub mod library {
    use super::*;
    use crate::jobs::{Link, Msg};
    use std::collections::HashMap;
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::io::{Read, Write};
    use std::path::Path;
    use std::sync::atomic::AtomicU64;
    use std::time::{Duration, Instant};

    const LIMIT: usize = 6 * 1024 * 1024;
    const MAX_SIDE: usize = 64;
    static TURN: AtomicU64 = AtomicU64::new(0);

    pub fn current(turn: u64) -> bool { TURN.load(Relaxed) == turn }

    fn key(app: &apps::App, size: u32) -> u64 {
        let mut h = DefaultHasher::new();
        (&app.id, &app.name, &app.target, &app.place, size).hash(&mut h);
        // Do not query a remote share for file attributes at sign-in.
        if app.target.as_bytes().get(1..3) == Some(b":\\") {
            std::fs::metadata(&app.target).and_then(|m| m.modified()).ok().hash(&mut h);
        }
        h.finish()
    }

    // The file contains only hashes, dimensions and premultiplied pixels.
    // Reject partial or malformed entries before passing them to Direct2D.
    fn unpack(bytes: &[u8]) -> Option<HashMap<u64, Pixels>> {
        if bytes.len() > LIMIT { return None; }
        let mut input = bytes.strip_prefix(b"SIL1")?;
        let mut out = HashMap::new();
        while !input.is_empty() {
            let (header, rest) = input.split_at_checked(10)?;
            let hash = u64::from_le_bytes(header[..8].try_into().ok()?);
            let (w, h) = (header[8] as usize, header[9] as usize);
            if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || out.len() >= 2048 { return None; }
            let (bgra, next) = rest.split_at_checked(w * h * 4)?;
            out.insert(hash, Pixels { w: w as u32, h: h as u32, bgra: bgra.to_vec() });
            input = next;
        }
        Some(out)
    }

    fn read(path: &Path) -> Option<HashMap<u64, Pixels>> {
        let file = std::fs::File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        if meta.len() > LIMIT as u64 || meta.modified().ok()?.elapsed().ok()? > Duration::from_secs(7 * 86400) { return None; }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(LIMIT as u64 + 1).read_to_end(&mut bytes).ok()?;
        unpack(&bytes)
    }

    fn thumbnail(id: &str, size: u32) -> Option<Pixels> {
        let p = apps::icon(id, size as i32, false).or_else(|| apps::sender_icon(id))?;
        if p.w == 0 || p.h == 0 { return None; }
        let side = p.w.max(p.h);
        if side <= size { return Some(p); }
        Some(p.shrink(p.w * size / side, p.h * size / side))
    }

    pub fn prepare(link: &Link, apps: &[apps::App], scale: f32) {
        let turn = TURN.fetch_add(1, Relaxed) + 1;
        if apps.is_empty() { return; }
        let size = (28. * scale).ceil().clamp(32., MAX_SIDE as f32) as u32;
        let limit = (LIMIT - 4) / (10 + size as usize * size as usize * 4);
        let list: Vec<_> = apps.iter().take(limit).cloned().collect();
        let link = link.clone();
        tbetter_platform::util::thread("app pictures", move || {
            use windows::Win32::System::Threading::*;
            unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
            let dir = tbetter_platform::util::data_dir().join("cache");
            let path = dir.join("app-pictures-v1.bin");
            let mut cached = read(&path).unwrap_or_default();
            let mut missing = Vec::new();
            let mut ready = Vec::new();
            let mut packed = Vec::new();
            packed.extend_from_slice(b"SIL1");
            let mut add = |hash: u64, p: &Pixels| {
                packed.extend_from_slice(&hash.to_le_bytes());
                packed.extend_from_slice(&[p.w as u8, p.h as u8]);
                packed.extend_from_slice(&p.bgra);
            };
            for app in list {
                if !current(turn) { return; }
                let hash = key(&app, size);
                if let Some(p) = cached.remove(&hash) {
                    add(hash, &p);
                    ready.push((app.id, p));
                } else {
                    missing.push((app.id, hash));
                }
            }
            if !ready.is_empty() { link.send(Msg::LibraryIcons(turn, std::mem::take(&mut ready))); }
            if missing.is_empty() && cached.is_empty() { return; }
            // Preserve list order on the first run. The foreground loader is
            // independent, so searches and alphabet jumps can bypass this work.
            let mut last = Instant::now();
            for (id, hash) in missing {
                if !current(turn) { return; }
                if let Some(p) = thumbnail(&id, size) {
                    add(hash, &p);
                    ready.push((id, p));
                }
                if !ready.is_empty() && (ready.len() >= 32 || last.elapsed() > Duration::from_millis(100)) {
                    link.send(Msg::LibraryIcons(turn, std::mem::take(&mut ready)));
                    last = Instant::now();
                }
            }
            if !ready.is_empty() { link.send(Msg::LibraryIcons(turn, ready)); }
            if !current(turn) || packed.len() > LIMIT { return; }
            let tmp = dir.join(format!("pictures-{}-{turn}.tmp", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::File::create_new(&tmp).and_then(|mut f| f.write_all(&packed)).is_ok() && current(turn) {
                let _ = std::fs::rename(&tmp, path);
            }
            let _ = std::fs::remove_file(tmp);
        });
    }

    #[test]
    fn icon_cache_checks_dimensions_and_truncation() {
        let mut bytes = b"SIL1".to_vec();
        bytes.extend_from_slice(&123u64.to_le_bytes());
        bytes.extend_from_slice(&[2, 1, 0, 0, 0, 0, 1, 2, 3, 255]);
        let p = unpack(&bytes).unwrap().remove(&123).unwrap();
        assert_eq!((p.w, p.h, p.bgra.len()), (2, 1, 8));
        assert!(unpack(&bytes[..bytes.len()-1]).is_none());
        bytes[12] = 0;
        assert!(unpack(&bytes).is_none());
        bytes[12] = 255;
        assert!(unpack(&bytes).is_none());
        assert!(unpack(b"bad").is_none());
    }
}
