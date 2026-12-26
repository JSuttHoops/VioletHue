//! Only the soft background uses a coarse grid. All text, previews, controls
//! and page pixels are drawn at native resolution on top of it.
use super::{Canvas, Color, H, PAPER, TOP, W, mix};

const STEP: usize = 4;
const WIDTH: usize = W as usize;
const HEIGHT: usize = H as usize;
const COLS: usize = WIDTH / STEP;
const ROWS: usize = HEIGHT / STEP;
const _: () = assert!(WIDTH.is_multiple_of(STEP) && HEIGHT.is_multiple_of(STEP));

pub(super) struct Background(Box<[Color]>);

/// Only extend color into the area under the system clock and battery.
/// Sample the rendered edge so Reader and both engines share the same path.
/// Median brightness keeps a few glyphs or icons from changing the fill.
pub(super) fn extend_page(canvas: &mut Canvas) {
    let (status, page) = canvas.px.split_at_mut(TOP as usize * WIDTH);
    let mut samples: [Color; 9] =
        std::array::from_fn(|i| page[2 * WIDTH + (2 * i + 1) * WIDTH / 18]);
    let (_, middle, _) = samples.select_nth_unstable_by_key(4, |&pixel| {
        let [b, g, r, _] = pixel.to_le_bytes();
        3 * r as u16 + 6 * g as u16 + b as u16
    });
    status.fill(*middle | 0xff00_0000);
}

fn color(x: usize, y: usize) -> Color {
    let v = y as f32 / HEIGHT as f32;
    let u = x as f32 / WIDTH as f32;
    let left = mix(0xffe5e3ff, 0xffe4e0ff, v);
    let right = mix(0xfff0edfc, 0xfffff4ec, (v * 1.4).min(1.));
    let glow = (1. - ((u - 0.78).powi(2) * 2.1 + (v - 0.34).powi(2) * 5.5)).clamp(0., 1.);
    let tint = mix(mix(left, right, u), 0xffffe6db, glow * 0.72);
    mix(tint, 0xffdedaff, (v - 0.63).max(0.) * 1.15)
}

impl Default for Background {
    fn default() -> Self {
        let mut pixels = Vec::with_capacity(COLS * ROWS);
        for y in (STEP / 2..HEIGHT).step_by(STEP) {
            for x in (STEP / 2..WIDTH).step_by(STEP) {
                pixels.push(color(x, y));
            }
        }
        Self(pixels.into_boxed_slice())
    }
}

impl Background {
    // Restore only the cells behind the opening dots. Do not save a second
    // backing image or repaint the entire keyboard between animation frames.
    pub(super) fn restore_light(&self, canvas: &mut Canvas, area: super::Rect) {
        for y in (area.y0 as usize..area.y1 as usize).step_by(STEP) {
            for x in (area.x0 as usize..area.x1 as usize).step_by(STEP) {
                let color = mix(self.0[y / STEP * COLS + x / STEP], PAPER, 0.54);
                canvas.fill(
                    super::Rect::new(x as i32, y as i32, (x + STEP) as i32, (y + STEP) as i32),
                    color,
                );
            }
        }
    }

    pub fn paint(&self, canvas: &mut Canvas, light: bool) {
        // Expand one scanline at a time. Apply the home tint to the small
        // source grid, avoiding a second alpha pass across the whole screen.
        for (y, row) in self.0.as_chunks::<COLS>().0.iter().enumerate() {
            let first = y * STEP;
            let end = (y + 1) * STEP;
            let slice = &mut canvas.px[first * WIDTH..end * WIDTH];
            let (line, rest) = slice.split_at_mut(WIDTH);
            for (chunk, &value) in line.as_chunks_mut::<STEP>().0.iter_mut().zip(row) {
                chunk.fill(if light {
                    mix(value, PAPER, 0.54)
                } else {
                    value
                });
            }
            for dst in rest.as_chunks_mut::<WIDTH>().0 {
                dst.copy_from_slice(line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_edge_extends_only_the_dominant_color_above_the_viewport() {
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        let top = TOP as usize * WIDTH;
        for color in [0xff1b1922, 0xff000000, 0xfff8f6ef] {
            canvas.px[top..].fill(color);
            canvas.px[top + 2 * WIDTH..top + 2 * WIDTH + 300].fill(!color | 0xff00_0000);
            let before = canvas.px[top..].to_vec();
            extend_page(&mut canvas);
            assert!(canvas.px[..top].iter().all(|&v| v == color));
            assert!(canvas.px[top..] == before);
        }
    }
    #[test]
    fn small_backdrop_covers_the_status_area_and_keeps_full_size_tones() {
        let bg = Background::default();
        assert_eq!(std::mem::size_of_val(&*bg.0), 288_000);
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        canvas.px.fill(0x12345678);
        bg.paint(&mut canvas, true);
        assert_eq!(canvas.px[0], mix(color(2, 2), PAPER, 0.54));
        assert_eq!(canvas.px[74 * WIDTH], mix(color(2, 74), PAPER, 0.54));
        bg.paint(&mut canvas, false);
        for y in (0..HEIGHT).step_by(11) {
            for x in (0..WIDTH).step_by(7) {
                let a = canvas.px[y * WIDTH + x];
                let b = color(x, y);
                for (p, q) in a.to_le_bytes().into_iter().zip(b.to_le_bytes()) {
                    assert!(p.abs_diff(q) <= 3, "tone changed at ({x}, {y})");
                }
            }
        }
    }
}
