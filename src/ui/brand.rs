//! Native dot artwork. Coordinates are in dot pitches, with the globe at (0, 0).
//! The same final geometry is used for the start screen and page loads.
use super::{BLOOM_MS, Canvas, Color, Rect, W, mix};
use std::f32::consts::TAU;

pub(super) const CENTER: i32 = 337;
pub(super) const PITCH: f32 = 6.5;
// Aligned to the backdrop's 4 px cells, clear of the wordmark and search sheet.
pub(super) const DAMAGE: Rect = Rect::new(272, 248, 448, 424);
const GRAPHITE: Color = 0xff302643;

fn flower(mut dot: impl FnMut(f32, f32, f32, Color, f32)) {
    // Rim, equator and two meridians. Share the dots at intersections.
    for i in 0..24 {
        let (x, y) = (TAU * i as f32 / 24.).sin_cos();
        dot(4. * x, 4. * y, 0.395, GRAPHITE, 0.);
    }
    for i in -3..=3 {
        dot(i as f32, 0., 0.38, GRAPHITE, 0.);
    }
    for sx in [-1., 1.] {
        for sy in [-1., 1.] {
            for (x, y) in [(1.9, 1.), (1.62, 2.), (1.01, 2.9)] {
                dot(x * sx, y * sy, 0.37, GRAPHITE, 0.);
            }
        }
    }

    // Rotate one petal five times. Stagger the rows and taper the edges.
    let rows = [6, 7, 8, 8, 6, 4];
    for petal in 0..5 {
        let (sin, cos) = (TAU * petal as f32 / 5.).sin_cos();
        for (row, count) in rows.into_iter().enumerate() {
            let (radius, color) = match row {
                0 | 1 => (0.405, 0xff6431d3),
                2 => (0.405, 0xff7943f2),
                3 => (0.38, 0xff7943f2),
                4 => (0.38, 0xffa175fe),
                _ => (0.34, 0xffa175fe),
            };
            let delay = 0.08 + row as f32 * 0.03 + petal as f32 * 0.018;
            for col in 0..count {
                let x = col as f32 - (count - 1) as f32 / 2.;
                let y = 6. + row as f32 - 0.068 * x * x;
                dot(x * cos + y * sin, y * cos - x * sin, radius, color, delay);
            }
        }
    }
}

pub(super) fn draw(c: &mut Canvas, cy: i32, pitch: f32, elapsed: u64) {
    let phase = elapsed as f32 / BLOOM_MS as f32;
    let mut index = 0;
    flower(|mut x, mut y, mut r, mut ink, delay| {
        if elapsed < BLOOM_MS {
            // Stable spiral seeds keep each particle on the same path even if a
            // frame is skipped. Advance with elapsed time, with no particle buffer.
            let seed = (index * 73 % 239) as f32 / 239.;
            let duration = if ink == GRAPHITE { 0.44 } else { 0.62 };
            let t = ((phase - delay - seed * 0.075) / duration).clamp(0., 1.);
            if t < 1. {
                let u = t * t * (3. - 2. * t);
                let start = index as f32 * 2.399_963; // Golden angle.
                let distance = 0.76 * (index as f32 + 0.5).sqrt();
                // Interpolate in polar coordinates so petals never cross the globe.
                let end = y.atan2(x);
                let arc = (start - end + TAU * 0.25).rem_euclid(TAU) - TAU * 0.25;
                let (sin, cos) = (end + arc * (1. - u)).sin_cos();
                let radial = distance + (x.hypot(y) - distance) * u;
                x = cos * radial;
                y = sin * radial;
                r *= 1. - (1. - u) * (0.75 - 0.28 * seed);
                ink = mix(0xffc1a6f5, ink, 0.25 + 0.75 * u);
            }
            index += 1;
        }
        c.circle(
            W as f32 / 2. + x * pitch,
            cy as f32 + y * pitch,
            r * pitch,
            ink,
        );
    });
}
