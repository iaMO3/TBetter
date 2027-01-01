//! CPU setup for a compositor approximation of RustyFiles' regular glass.
//! Adapted from rf-glass/src/{gpu.rs,glass.hlsl}, commit 349b89cda1886ec3.
//! Copyright (c) 2026 Özer Güzel (gelenmedya), MIT. See LICENSE-RustyFiles.
use std::f32::consts::FRAC_PI_4;

pub const FROST: f32 = 10.351;
pub const SATURATION: f32 = 2.252;
pub const EDGE_FROST: f32 = 0.12;
pub const MAX_BEZEL: f32 = 44.;

// In TBetter, the Tint slider spans 0.30 through 0.95. Map that back
// to the reference 0..100 scale before combining luminance and tint.
pub fn film(tint: f32, dark: bool) -> (f32, u32) {
    let t = ((tint - 0.30) / 0.65).clamp(0., 1.);
    // lerp(c * lum * contrast + 0.5 * (1 - contrast), tint_rgb, alpha)
    // expressed as one source-over color node.
    if dark {
        let alpha = t * 0.20;
        let opacity = 1. - (1. - alpha) * (1. - t * 0.40);
        let channel = |v: f32| (v * alpha / opacity.max(0.0001)).round() as u32;
        (opacity, channel(20.) * 0x010100 + channel(24.))
    } else {
        let alpha = if t <= 0.5 { 1.4 * t } else { 0.7 + 0.44 * (t - 0.5) };
        let opacity = 1. - 0.9 * (1. - alpha);
        let white = (255. * (alpha + 0.05 * (1. - alpha)) / opacity).round() as u32;
        (opacity, white * 0x010101)
    }
}

fn height(t: f32) -> f32 {
    (1. - (1. - t).powi(4)).max(0.).sqrt().sqrt()
}

/// Inward displacement in units of rim width. Differentiate the quartic
/// profile, then refract at the air/glass boundary (index 1.5).
pub fn shift(t: f32, strength: u8) -> f32 {
    let s = strength.min(100) as f32;
    let depth = if s <= 67. { s * 1.6 / 67. } else { 1.6 + (s - 67.) * 0.8 / 33. };
    let at = t.clamp(0.001, 1.);
    let angle = ((height((at + 0.001).min(1.)) - height(at)) * 1000. * depth).atan();
    depth * (angle - (angle.sin() / 1.5).asin()).tan()
}

pub fn rim_light(angle: f32) -> f32 {
    let facing = (angle + 3. * FRAC_PI_4).cos();
    let front = facing.max(0.).powf(1.6);
    let back = (-facing).max(0.).powf(2.2) * 0.55;
    0.25 * (0.22 + 0.78 * (front + back))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_rim_falls_to_zero_at_the_flat_center() {
        // A full 44 px band bends light by about 77 px at the default depth.
        assert!((shift(0., 67) * MAX_BEZEL - 77.).abs() < 2.);
        for strength in 0..=100 {
            let mut last = f32::MAX;
            for step in 0..=100 {
                let d = shift(step as f32 / 100., strength);
                assert!(d.is_finite() && d >= 0. && d <= last + 0.001);
                last = d;
            }
            assert_eq!(last, 0.);
        }
        assert_eq!(shift(0., 0), 0.);
        assert!(rim_light(-3. * FRAC_PI_4) > rim_light(FRAC_PI_4));
    }

    #[test]
    fn grading_matches_regular_dark_and_light_transmission() {
        assert!((film(0.625, true).0 - 0.28).abs() < 0.0001);
        assert!((film(0.625, false).0 - 0.73).abs() < 0.0001);
        assert_eq!(film(0.30, true).0, 0.);
        for dark in [true, false] {
            assert!(film(0.95, dark).0 > film(0.625, dark).0);
        }
    }
}
