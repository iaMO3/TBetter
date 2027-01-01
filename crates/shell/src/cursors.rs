//! Native cursor shapes. Windows owns the installed handles and animates the busy ring.
use tbetter_compose::{Gfx, Painter};
use tbetter_core::color::{Color, rgb};
use tbetter_core::rect;
use tbetter_platform::util;
use std::fs;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

const PEN: SYSTEM_CURSOR_ID = SYSTEM_CURSOR_ID(32631);
const PIN: SYSTEM_CURSOR_ID = SYSTEM_CURSOR_ID(32671);
const PERSON: SYSTEM_CURSOR_ID = SYSTEM_CURSOR_ID(32672);
const ROLES: &[SYSTEM_CURSOR_ID] =
    &[OCR_NORMAL, OCR_HAND, OCR_IBEAM, OCR_CROSS, OCR_SIZEWE, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZENESW, OCR_SIZEALL, OCR_NO, OCR_UP, OCR_HELP, OCR_WAIT, OCR_APPSTARTING, PEN, PIN, PERSON];

fn hotspot(role: SYSTEM_CURSOR_ID) -> (u16, u16) {
    match role {
        OCR_NORMAL | OCR_APPSTARTING | OCR_HELP | PEN => (3, 3),
        OCR_HAND | PIN | PERSON => (11, 3),
        OCR_UP => (16, 3),
        _ => (16, 16),
    }
}

fn draw(p: &Painter, role: SYSTEM_CURSOR_ID, accent: Color, phase: f32) {
    let ink = rgb(0x100f16);
    let white = Color::WHITE;
    let stroke = |path: &[(f32, f32)]| {
        p.outline(path, 5.0, ink, None);
        p.outline(path, 2.4, white, None);
    };
    match role {
        OCR_NORMAL | OCR_APPSTARTING | OCR_HELP => {
            p.outline(&[(3., 3.), (5., 26.), (11., 20.), (15., 28.), (19., 26.), (15., 18.), (24., 18.)], 2.2, ink, Some(white));
            p.outline(&[(7., 13.), (7.5, 19.), (11., 16.)], 1.2, accent, Some(accent));
            if role == OCR_HELP {
                p.circle(24., 8., 7., ink);
                p.arc(24., 6.5, 2.4, 1.8, -0.23, 0.5, white);
                p.circle(24., 12., 1.2, accent);
            }
        }
        OCR_HAND | PIN | PERSON => {
            for (width, color) in [(7.0, ink), (4.0, white)] {
                p.fill(rect(8., 13., 18., 16.).inset((4.0 - width) / 2., (4.0 - width) / 2.), 7., color);
                for (x, y) in [(11., 5.), (15.5, 11.), (20., 12.5), (24., 15.)] {
                    p.outline(&[(x, y), (x, 21.)], width, color, None);
                }
                p.outline(&[(5., 16.), (12., 24.)], width, color, None);
            }
            p.fill(rect(12., 24., 10., 2.5), 1.25, accent);
            if role == PIN {
                p.outline(&[(23., 5.), (25., 9.), (28., 5.)], 2., ink, Some(ink));
                p.circle(25.5, 5., 4.7, ink);
                p.circle(25.5, 5., 2.7, accent);
            } else if role == PERSON {
                p.circle(25., 4., 3.5, ink);
                p.circle(25., 4., 2., accent);
                p.fill(rect(19., 7., 12., 4.), 2., ink);
            }
        }
        OCR_IBEAM => {
            for (width, color) in [(4.6, white), (2.3, ink)] {
                for path in [&[(11., 4.), (16., 6.), (21., 4.)][..], &[(16., 6.), (16., 26.)], &[(11., 28.), (16., 26.), (21., 28.)]] {
                    p.outline(path, width, color, None);
                }
            }
        }
        OCR_CROSS => {
            for (width, color) in [(4.8, white), (2.0, ink)] {
                p.arc(16., 16., 9., width, 0., 1., color);
                for (x, y) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                    p.outline(&[(16. + 7. * x, 16. + 7. * y), (16. + 13. * x, 16. + 13. * y)], width, color, None);
                }
            }
            p.circle(16., 16., 2., accent);
        }
        OCR_NO => {
            p.arc(16., 16., 11., 5., 0., 1., ink);
            p.arc(16., 16., 11., 2.5, 0., 1., white);
            stroke(&[(9., 9.), (23., 23.)]);
        }
        PEN => {
            p.outline(&[(3., 3.), (10., 5.), (28., 23.), (23., 28.), (5., 10.)], 2., ink, Some(white));
            p.outline(&[(20., 23.), (23., 20.)], 3., accent, None);
        }
        OCR_WAIT => {}
        _ => {
            let angle = match role {
                OCR_SIZEWE => 0.,
                OCR_SIZENWSE => 45.,
                OCR_SIZENESW => -45.,
                _ => 90.,
            };
            let count = match role {
                OCR_UP => 1,
                OCR_SIZEALL => 4,
                _ => 2,
            };
            for i in 0..count {
                let degrees: f32 = angle + i as f32 * if count == 4 { 90. } else { 180. };
                let (s, c) = degrees.to_radians().sin_cos();
                let point = |x: f32, y: f32| (16. + x * c - y * s, 16. + x * s + y * c);
                stroke(&[point(-7., -4.5), point(-12., 0.), point(-7., 4.5)]);
                if role == OCR_UP {
                    stroke(&[point(-10., 0.), point(11., 0.)]);
                }
            }
            if role != OCR_UP {
                p.circle(16., 16., 2., accent);
            }
        }
    }
    if matches!(role, OCR_WAIT | OCR_APPSTARTING) {
        let (x, y, r, width) = if role == OCR_WAIT { (16., 16., 10., 4.) } else { (24., 8., 5., 2.5) };
        p.arc(x, y, r, width + 3.5, phase, phase + 0.71, ink);
        p.arc(x, y, r, width + 1.6, phase, phase + 0.71, white);
        p.arc(x, y, r, width, phase, phase + 0.71, accent);
    }
}

// A 32-bit CUR contains a bottom-up DIB and a one-bit transparency mask.
fn cursor(role: SYSTEM_CURSOR_ID, pixels: &[u8]) -> Vec<u8> {
    let (x, y) = hotspot(role);
    let mut bytes = vec![0, 0, 2, 0, 1, 0, 32, 32, 0, 0];
    bytes.extend(x.to_le_bytes());
    bytes.extend(y.to_le_bytes());
    for field in [4264u32, 22, 40, 32, 64, 0x0020_0001, 0, 4096, 0, 0, 0, 0] {
        bytes.extend(field.to_le_bytes());
    }
    for row in pixels.chunks_exact(128).rev() {
        for pixel in row.chunks_exact(4) {
            let alpha = pixel[3] as u32;
            for channel in &pixel[..3] {
                bytes.push((u32::from(*channel) * 255 / alpha.max(1)).min(255) as u8);
            }
            bytes.push(pixel[3]);
        }
    }
    bytes.resize(bytes.len() + 128, 0);
    bytes
}

fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = tag.to_vec();
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
    bytes
}

fn animated(frames: Vec<Vec<u8>>) -> Vec<u8> {
    let mut riff = b"ACON".to_vec();
    let n = frames.len() as u32;
    let header: Vec<_> = [36, n, n, 0, 0, 0, 0, 2, 1].into_iter().flat_map(u32::to_le_bytes).collect();
    riff.extend(chunk(b"anih", &header));
    let mut list = b"fram".to_vec();
    for frame in frames {
        list.extend(chunk(b"icon", &frame));
    }
    riff.extend(chunk(b"LIST", &list));
    chunk(b"RIFF", &riff)
}

#[derive(Default)]
pub struct Scheme {
    current: Option<(Color, bool)>,
}

impl Scheme {
    pub fn update(&mut self, gfx: &Gfx, requested: Option<(Color, bool)>) {
        if self.current == requested {
            return;
        }
        if let Some((accent, motion)) = requested {
            if install(gfx, accent, motion).is_ok() {
                self.current = requested;
                return;
            }
        }
        restore();
        self.current = None;
    }
}

fn install(gfx: &Gfx, accent: Color, motion: bool) -> Result<(), Box<dyn std::error::Error>> {
    let dir = util::data_dir().join("Pointers");
    fs::create_dir_all(&dir)?;
    for &role in ROLES {
        let moving = motion && matches!(role, OCR_WAIT | OCR_APPSTARTING);
        let frame = |phase| gfx.offscreen(32, 32, 1., |p| draw(p, role, accent, phase)).map(|px| cursor(role, &px));
        let data = if moving {
            let frames = (0..24).map(|n| frame(n as f32 / 24.)).collect::<windows::core::Result<Vec<_>>>()?;
            animated(frames)
        } else {
            frame(0.)?
        };
        let path = dir.join(format!("{}.{}", role.0, if moving { "ani" } else { "cur" }));
        fs::write(&path, data)?;
        unsafe {
            let handle = LoadCursorFromFileW(&HSTRING::from(path.as_os_str()))?;
            if let Err(error) = SetSystemCursor(handle, role) {
                let _ = DestroyCursor(handle);
                if !matches!(role, PEN | PIN | PERSON) {
                    return Err(error.into());
                }
            }
        }
    }
    Ok(())
}

pub fn restore() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
}
