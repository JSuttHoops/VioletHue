//! A view owns exactly one copy of its latest complete frame. The C++ callback
//! lends us its memory until return. Discard impossible and pre-resize paints.
use engine::violet::{Canvas, Rect};
pub const WIDTH: usize = 720;
pub const HEIGHT: usize = 1600;

#[derive(Default)]
pub(super) struct Frame {
    pub(super) height: usize,
    pub pixels: Vec<u32>,
    pub dirty: bool,
}
impl Frame {
    pub fn resize(&mut self, h: i32) {
        let h = h.clamp(1, HEIGHT as i32) as usize;
        if h != self.height {
            self.clear();
            self.height = h;
        }
    }
    pub fn clear(&mut self) {
        self.pixels.clear();
        self.dirty = true;
    }
    pub fn trim(&mut self) {
        self.clear();
        self.pixels.shrink_to_fit();
    }
    pub fn bytes(&self, w: u32, h: u32, pitch: u32) -> Option<usize> {
        if w as usize != WIDTH
            || h == 0
            || h as usize != self.height
            || !(WIDTH * 4..=WIDTH * 8).contains(&(pitch as usize))
        {
            return None;
        }
        (h as usize - 1)
            .checked_mul(pitch as usize)?
            .checked_add(WIDTH * 4)
    }
    pub fn copy(&mut self, src: &[u8], stride: usize) -> bool {
        if self.height == 0
            || stride < WIDTH * 4
            || src.len() < (self.height - 1) * stride + WIDTH * 4
        {
            return false;
        }
        self.pixels.resize(WIDTH * self.height, 0);
        for (dst, row) in self
            .pixels
            .as_chunks_mut::<WIDTH>()
            .0
            .iter_mut()
            .zip(src.chunks(stride))
        {
            for (pixel, b) in dst.iter_mut().zip(row.as_chunks::<4>().0) {
                *pixel = u32::from_le_bytes([b[0], b[1], b[2], 0xff]);
            }
        }
        self.dirty = true;
        true
    }
    pub fn paint(&self, c: &mut Canvas, viewport: Rect) -> bool {
        if self.pixels.is_empty()
            || viewport.width() != WIDTH as i32
            || viewport.height() != self.height as i32
        {
            return false;
        }
        let r = viewport.intersect(c.clip()).intersect(c.bounds());
        if r.is_empty() {
            return false;
        }
        let left = (r.x0 - viewport.x0) as usize;
        let right = (r.x1 - viewport.x0).min(WIDTH as i32) as usize;
        if left >= right {
            return false;
        }
        for y in r.y0..r.y1.min(viewport.y0 + self.height as i32) {
            let offset = (y - viewport.y0) as usize * WIDTH;
            let start = y as usize * c.w + r.x0 as usize;
            c.px[start..start + right - left]
                .copy_from_slice(&self.pixels[offset + left..offset + right]);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_lifetime_stride_and_alpha() {
        let mut f = Frame::default();
        f.resize(2);
        assert!(f.bytes(719, 2, 2880).is_none());
        assert!(f.bytes(720, 2, 2879).is_none());
        assert!(f.bytes(720, u32::MAX, 2880).is_none());
        assert!(f.bytes(720, 2, u32::MAX).is_none());
        let mut src = vec![0; f.bytes(720, 2, 2900).unwrap()];
        src[2900..2904].copy_from_slice(&[10, 20, 30, 0]);
        assert!(!f.copy(&src[..100], 2900));
        assert!(f.copy(&src, 2900));
        drop(src);
        assert_eq!(f.pixels[720], 0xff1e140a);
        let mut c = Canvas::new(720, 10);
        let r = Rect::new(0, 4, 720, 6);
        assert!(f.paint(&mut c, r));
        assert!(!f.paint(&mut c, Rect::new(0, 4, 720, 7)));
        assert_eq!(c.get(0, 5), 0xff1e140a);
        assert_ne!(c.get(0, 6), 0xff1e140a);
        f.resize(3);
        assert!(!f.paint(&mut c, r));
        assert!(f.bytes(720, 2, 2880).is_none());
        f.trim();
        assert_eq!(f.pixels.capacity(), 0);
    }
}
