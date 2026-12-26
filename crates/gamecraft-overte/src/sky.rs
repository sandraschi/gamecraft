//! The night outside the tower, as an equirectangular picture. It is also the ambient light,
//! which is what brass and gold reflect, so it has a warm band and a moon.

use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;

const W: u16 = 1024;
const H: u16 = 512;

fn byte(v: f32) -> u8 {
    // clamped to 0..=255 just before
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    b
}

/// The picture as a PNG file.
#[must_use]
pub fn png() -> Vec<u8> {
    let mut img = RgbImage::new(u32::from(W), u32::from(H));
    for y in 0..H {
        let up = 1.0 - 2.0 * f32::from(y) / f32::from(H); // 1 zenith, -1 nadir
        for x in 0..W {
            let round = f32::from(x) / f32::from(W);
            let warm = (-((up + 0.05) * 5.0).powi(2)).exp();
            let high = up.max(0.0);
            let mut c = [
                0.035 + 0.42 * warm,
                0.04 + 0.25 * warm + 0.03 * high,
                0.075 + 0.11 * warm + 0.10 * high,
            ];
            // the moon and its glow
            let (dx, dy) = ((round - 0.62) * 2.0, up - 0.55);
            let d = (dx * dx + dy * dy).sqrt();
            let moon = (1.0 - (d - 0.055) * 60.0).clamp(0.0, 1.0) + 0.35 * (-d * 7.0).exp();
            for (v, tint) in c.iter_mut().zip([0.85, 0.92, 1.0]) {
                *v += moon * tint;
            }
            img.put_pixel(u32::from(x), u32::from(y), Rgb(c.map(byte)));
        }
    }
    // stars, from a fixed xorshift
    let mut seed = 0x5E7A_1234_u32;
    for _ in 0..900 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let (x, y) = (seed % u32::from(W), (seed >> 12) % (u32::from(H) * 2 / 5));
        let light = 120 + (seed >> 24) / 2;
        let v = u8::try_from(light).unwrap_or(255);
        img.put_pixel(x, y, Rgb([v, v, v.saturating_add(20)]));
    }
    let mut out = Cursor::new(Vec::new());
    if img.write_to(&mut out, ImageFormat::Png).is_err() {
        return Vec::new();
    }
    out.into_inner()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_sky_is_a_png() {
        assert!(super::png().starts_with(b"\x89PNG"));
    }
}
