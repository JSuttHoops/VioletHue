//! Keep decoded pixels close to the reading position. A long article
//! can show its last photograph without retaining all the earlier ones.
use super::{Pictures, Protection, ResourceKind, address, image, layout, native::Url};

const MARGIN: i32 = 240;
const MAX_NEARBY: usize = 8;
pub(super) const BUDGET: usize = 6 << 20;
pub(super) type Job = (String, u32);

#[derive(Default)]
pub(super) struct Window {
    base: Option<Url>,
    policy: Protection,
    area: Option<(i32, i32)>,
    slots: Vec<Job>,
    next: usize,
    decoded: Pictures,
}

impl Window {
    pub(super) fn on_page(location: &str, policy: Protection) -> Self {
        Self {
            base: Url::parse(location),
            policy,
            ..Self::default()
        }
    }

    pub(super) fn set_protection(&mut self, policy: Protection) {
        if (policy.enabled, policy.ads, policy.trackers)
            != (self.policy.enabled, self.policy.ads, self.policy.trackers)
        {
            self.area = None;
        }
        self.policy = policy;
    }

    /// A Reader switch or reflow can change every image rectangle at the
    /// same scroll offset. Keep useful cached pixels and replan immediately.
    pub(super) fn relayout(&mut self, images: &[layout::ImageSlot], y: i32, h: i32) {
        self.area = None;
        self.plan(images, y, h);
    }

    pub(super) fn get(&self, key: &str) -> Option<&image::DecodedImage> {
        self.decoded.get(key)
    }

    /// Unknown dimensions get a reserved slot. Fit the decoded image
    /// inside that box without distorting it or moving text during a scroll.
    pub(super) fn fit_images(&self, page: &mut layout::Layout) {
        for (&item, &index) in &page.image_items {
            let slot = &page.images[index];
            if slot.cover {
                continue;
            }
            let Some(image) = self.get(&slot.src) else {
                continue;
            };
            let layout::Item::Fill { r, .. } = &mut page.items[item] else {
                continue;
            };
            let bounds = slot.rect;
            let scale = (bounds.width() as f32 / image.width.max(1) as f32)
                .min(bounds.height() as f32 / image.height.max(1) as f32);
            let w = (image.width as f32 * scale).round().max(1.) as i32;
            let h = (image.height as f32 * scale).round().max(1.) as i32;
            let x = bounds.x0 + (bounds.width() - w) / 2;
            let y = bounds.y0 + (bounds.height() - h) / 2;
            *r = engine::violet::Rect::new(x, y, x + w, y + h);
        }
    }

    pub(super) fn budget(&self) -> usize {
        BUDGET.saturating_sub(
            self.decoded
                .values()
                .map(image::DecodedImage::byte_size)
                .sum(),
        )
    }

    fn plan(&mut self, images: &[layout::ImageSlot], y: i32, height: i32) {
        if self
            .area
            .is_some_and(|(last, h)| h == height && last.abs_diff(y) < MARGIN as u32)
        {
            return;
        }
        self.area = Some((y, height));
        self.next = 0;
        self.slots.clear();
        let bottom = y.saturating_add(height);
        for margin in [0, MARGIN] {
            for image in images {
                let r = image.rect;
                if r.y1 <= y.saturating_sub(margin)
                    || r.y0 >= bottom.saturating_add(margin)
                    || (margin > 0 && r.y1 > y && r.y0 < bottom)
                    || r.is_empty()
                    || image.src.is_empty()
                    || image.src.len() > address::LIMIT
                {
                    continue;
                }
                let width = r.width().clamp(1, 720) as u32;
                if let Some((_, w)) = self.slots.iter_mut().find(|(key, _)| key == &image.src) {
                    *w = (*w).max(width);
                } else if self.slots.len() < MAX_NEARBY {
                    if self.policy.enabled
                        && (self.policy.ads || self.policy.trackers)
                        && !image.src.starts_with("data:")
                        && let Some(target) =
                            self.base.as_ref().and_then(|base| base.join(&image.src))
                        && self.policy.skip_resource(&target, ResourceKind::Image)
                    {
                        continue;
                    }
                    self.slots.push((image.src.clone(), width));
                }
            }
            if self.slots.len() == MAX_NEARBY {
                break;
            }
        }
        self.decoded
            .retain(|k, _| self.slots.iter().any(|(s, _)| k == s));
    }

    pub(super) fn batch(&mut self, images: &[layout::ImageSlot], y: i32, h: i32) -> Vec<Job> {
        if images.is_empty() {
            return Vec::new();
        }
        self.plan(images, y, h);
        let mut jobs = Vec::new();
        if self.next == self.slots.len() || self.budget() == 0 {
            return jobs;
        }
        while let Some((key, width)) = self.slots.get(self.next) {
            self.next += 1;
            if !self.decoded.contains_key(key) {
                jobs.push((key.clone(), *width));
                if jobs.len() == 2 {
                    break;
                }
            }
        }
        jobs
    }

    pub(super) fn insert(&mut self, photos: Pictures) -> bool {
        let mut remaining = self.budget();
        let mut changed = false;
        for (key, photo) in photos {
            if photo.byte_size() <= remaining && self.slots.iter().any(|(s, _)| s == &key) {
                remaining -= photo.byte_size();
                self.decoded.insert(key, photo);
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::violet::Rect;

    fn slot(name: &str, y: i32, width: i32) -> layout::ImageSlot {
        layout::ImageSlot {
            cover: false,
            mask: None,
            rect: Rect::new(0, y, width, y + 110),
            src: name.into(),
            alt: String::new(),
            natural_width: 0,
            natural_height: 0,
            link: None,
        }
    }
    fn photo(n: usize) -> image::DecodedImage {
        image::DecodedImage {
            width: n as u32,
            height: 1,
            pixels: vec![0; n],
        }
    }
    #[test]
    fn rejected_images_do_not_crowd_out_article_photos() {
        let mut w = Window::on_page("https://news.test/story", Protection::default());
        let mut list: Vec<_> = (0..MAX_NEARBY)
            .map(|i| slot(&format!("/ads/{i}.jpg"), 100, 220))
            .collect();
        list.push(slot("https://pixel.google-analytics.com/collect", 120, 1));
        list.push(slot("/photo.jpg", 200, 550));
        assert_eq!(w.batch(&list, 0, 740), [("/photo.jpg".into(), 550)]);
        assert!(w.batch(&list, 0, 740).is_empty());
        w.set_protection(Protection {
            enabled: false,
            ..Default::default()
        });
        assert_eq!(w.batch(&list, 0, 740)[0].0, "/ads/0.jpg");
    }
    #[test]
    fn select_visible_first_deduplicate_and_drop_offscreen_pixels() {
        let mut w = Window::default();
        let list = [
            slot("before", 2, 400),
            slot("thumb", 300, 30),
            slot("thumb", 500, 160),
            slot("hero", 700, 1100),
            slot("last", 20000, 500),
        ];
        assert_eq!(
            w.batch(&list, 220, 740),
            [("thumb".into(), 160), ("hero".into(), 720)]
        );
        assert!(w.insert(Pictures::from([("thumb".into(), photo(15))])));
        assert_eq!(w.budget(), BUDGET - 60);
        assert_eq!(w.batch(&list, 240, 740), [("before".into(), 400)]);
        assert!(w.batch(&list, 250, 740).is_empty());
        assert_eq!(w.batch(&list, 19500, 740), [("last".into(), 500)]);
        assert!(w.get("thumb").is_none());
        assert_eq!(w.budget(), BUDGET);
        assert!(!w.insert(Pictures::from([("hero".into(), photo(1))])));
    }

    #[test]
    fn unknown_image_dimensions_fit_without_resizing_the_column() {
        let mut page = layout::Layout::default();
        let mut window = Window::default();
        page.images.push(slot("photo", 100, 220));
        let rect = page.images[0].rect;
        page.items.push(layout::Item::Fill { r: rect, color: 0 });
        page.image_items.insert(0, 0);
        window.decoded.insert("photo".into(), photo(1));
        window.fit_images(&mut page);
        let layout::Item::Fill { r, .. } = page.items[0] else {
            panic!()
        };
        assert_eq!((r.x0, r.y0, r.width(), r.height()), (55, 100, 110, 110));
        assert_eq!(page.images[0].rect.width(), 220);
    }

    #[test]
    fn reader_replans_at_the_same_offset_and_reuses_shared_photos() {
        let mut w = Window::default();
        let shared = slot("shared", 60, 220);
        w.batch(std::slice::from_ref(&shared), 0, 740);
        assert!(w.insert(Pictures::from([("shared".into(), photo(50))])));
        let reading = [shared, slot("article", 250, 550)];
        w.relayout(&reading, 0, 740);
        assert_eq!(w.batch(&reading, 0, 740), [("article".into(), 550)]);
        assert!(w.get("shared").is_some());
    }

    #[test]
    fn decoded_byte_limit_and_two_at_a_time() {
        let mut w = Window::default();
        let list = (0..60)
            .map(|i| slot(&i.to_string(), i * 20, 80))
            .collect::<Vec<_>>();
        for _ in 0..4 {
            assert_eq!(w.batch(&list, 0, 1350).len(), 2);
        }
        assert!(w.batch(&list, 0, 1350).is_empty());
        assert!(!w.insert(Pictures::from([("0".into(), photo(BUDGET / 4 + 1))])));
        assert!(w.insert(Pictures::from([("1".into(), photo(BUDGET / 4))])));
        assert!(!w.insert(Pictures::from([("2".into(), photo(1))])));
        assert_eq!(w.budget(), 0);
    }
}
