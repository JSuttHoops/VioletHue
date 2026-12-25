use super::*;

// Large previews live only while the deck is visible. Recent switches
// share a fixed budget of small thumbnails, each with a short lifetime.
const PW: usize = 516;
const PH: usize = 1010;
struct Preview {
    id: Id,
    revision: u64,
    width: usize,
    pixels: Vec<u32>,
    expires: u64,
}

#[derive(Default)]
pub(super) struct Thumbnails {
    // The three visible cards, including the offscreen part of either neighbor.
    cards: Vec<(Id, Rect)>,
    live: Vec<Preview>,
    recent: Vec<Preview>,
}

impl Thumbnails {
    pub fn expire(&mut self, now: u64) {
        self.recent.retain(|p| now < p.expires);
    }
    pub fn maintain<E: Engine>(&mut self, app: &mut Browser<E>) {
        if app.expanding_tab() {
            // A sleeping tab can start loading while its last preview grows.
            // Keep just the selected frame, even if a repaint arrives mid-zoom.
            self.compact_others(app);
            return;
        }
        self.cards.clear();
        self.expire(app.now);
        self.recent.retain(|p| {
            app.tabs.by_id(p.id).is_some_and(|t| {
                !t.protected_input
                    && t.revision == p.revision
                    && (t.status == Status::Paused || app.query_new && app.panel == Panel::Search)
            })
        });
        if app.panel == Panel::Deck {
            self.live.retain(|p| {
                app.tabs.by_id(p.id).is_some_and(|t| {
                    t.revision == p.revision && t.status != Status::Paused && !t.protected_input
                })
            });
            return;
        }
        self.compact_others(app);
        self.live.clear();
    }

    // The outgoing page will be gone before the next paint. Only a small,
    // short-lived copy of a card already drawn in the deck may survive.
    fn compact_others<E: Engine>(&mut self, app: &Browser<E>) {
        let opening = app.panel == Panel::Search && app.query_new;
        let active = app.tabs.active();
        let mut i = 0;
        while i < self.live.len() {
            let p = &self.live[i];
            if Some(p.id) == active && !opening {
                i += 1;
                continue;
            }
            let mut p = self.live.swap_remove(i);
            if app.now >= p.expires
                || !app.tabs.by_id(p.id).is_some_and(|t| {
                    !t.protected_input
                        && t.revision == p.revision
                        && (opening || t.status == Status::Paused)
                })
            {
                continue;
            }
            if self.recent.len() == 3 {
                self.recent.remove(0);
            }
            p.compact();
            self.recent.push(p);
        }
    }
}

impl Preview {
    fn compact(&mut self) {
        let width = self.width / 2;
        for y in 0..PH / 2 {
            for x in 0..width {
                self.pixels[y * width + x] = self.pixels[2 * (y * self.width + x)];
            }
        }
        self.width = width;
        self.pixels.truncate(width * (PH / 2));
        self.pixels.shrink_to_fit();
    }
    fn capture<E: Engine>(app: &Browser<E>, tab: &Tab) -> Option<Self> {
        if tab.protected_input || matches!(tab.status, Status::Failed(_) | Status::Paused) {
            return None;
        }
        // Six overlapping strips replace a 3.76 MiB full-viewport allocation.
        Self::sample(app, tab, PAGE_H as usize / 6)
    }

    fn sample<E: Engine>(app: &Browser<E>, tab: &Tab, rows: usize) -> Option<Self> {
        // The extra row supplies the second bilinear sample at strip edges.
        let mut scratch = Canvas::new(W as usize, rows + 1);
        let mut top = 0;
        let (width, height) = (PW, PH);
        let mut pixels = Vec::with_capacity(width * height);
        let map = |n: usize, src: usize, dst: usize| ((n * 2 + 1) * src * 128 / dst) - 128;
        let columns: Vec<_> = (0..width).map(|x| map(x, W as usize, width)).collect();
        for y in 0..height {
            let v = map(y, PAGE_H as usize, height);
            let row = v >> 8;
            if y == 0 || row >= top + rows {
                top = row / rows * rows;
                let viewport = R(0, -(top as i32), W, PAGE_H - top as i32);
                if !E::OPAQUE_FRAME {
                    scratch.fill(scratch.bounds(), WHITE);
                }
                if !app.engine.paint(tab.id, &mut scratch, viewport) {
                    return None;
                }
            }
            let p = &scratch.px;
            for &u in &columns {
                use engine::violet::canvas::mix_w;
                let i = (row - top) * W as usize + (u >> 8);
                let j = i + W as usize;
                let t = (u & 255) as u32;
                pixels.push(mix_w(
                    mix_w(p[i], p[i + 1], t),
                    mix_w(p[j], p[j + 1], t),
                    (v & 255) as u32,
                ));
            }
        }
        Some(Self {
            id: tab.id,
            revision: tab.revision,
            width,
            pixels,
            expires: app.now.saturating_add(30_000),
        })
    }
    fn paint(&self, c: &mut Canvas, r: Rect, radius: i32, dim: u32) {
        let sx = r.width() as usize;
        let sy = r.height() as usize;
        let height = self.pixels.len() / self.width;
        let mut columns = [0; W as usize];
        for (x, v) in columns.iter_mut().enumerate().take(sx) {
            *v = x * self.width / sx;
        }
        let right = if c.clip().x1 < W {
            r.x1.min(c.clip().x1)
        } else {
            r.x1
        };
        for y in r.y0.max(TOP)..r.y1.min(H) {
            let dist = (y - r.y0).min(r.y1 - 1 - y);
            let corner = if dist < radius {
                let d = (radius - dist) as f32 - 0.5;
                radius - ((radius * radius) as f32 - d * d).sqrt().round() as i32
            } else {
                0
            };
            let start = (r.x0 + corner).max(0);
            let stop = (right - corner).min(W);
            let ty = (y - r.y0) as usize * height / sy;
            for x in start..stop {
                let pix = self.pixels[ty * self.width + columns[(x - r.x0) as usize]];
                c.px[(y * W + x) as usize] = if dim > 0 {
                    engine::violet::canvas::mix_w(pix, 0xff1d1a2c, dim)
                } else {
                    pix
                };
            }
        }
    }
}
impl Ui<'_> {
    pub(super) fn badge(
        &mut self,
        tab: Option<&Tab>,
        url: &str,
        title: &str,
        x: i32,
        y: i32,
        d: i32,
    ) {
        if let Some(icon) = tab
            .and_then(|t| t.icon.as_ref())
            .filter(|i| i.len() == 1024)
        {
            for j in 0..d {
                for i in 0..d {
                    let v = icon[(j * 32 / d * 32 + i * 32 / d) as usize];
                    self.c.blend8(
                        x + i - d / 2,
                        y + j - d / 2,
                        0xff000000 | v,
                        (v >> 24) as u8,
                    );
                }
            }
            return;
        }
        let hash = address::host(url)
            .bytes()
            .fold(0u32, |n, b| n.wrapping_mul(31) + b as u32);
        let palette = [
            0xff275954, 0xff4455bd, 0xffb05539, 0xff35275e, 0xff21637a, 0xff705143, PRIMARY,
        ];
        let (base, letter) = match address::local(url) {
            Some("guide") => (0xff174956, 'F'),
            Some("coast") => (0xffc44834, 'L'),
            Some("night") => (0xff202839, 'N'),
            Some("tides") => (0xff5933dd, 'T'),
            Some(_) => (PRIMARY, 'H'),
            None => (
                palette[hash as usize % palette.len()],
                title
                    .chars()
                    .find(|c| c.is_ascii_alphanumeric())
                    .unwrap_or('•')
                    .to_ascii_uppercase(),
            ),
        };
        self.c.circle(x as f32, y as f32, d as f32 / 2., base);
        self.mid(&letter.to_string(), x, y, d, medium(d * 3 / 5, WHITE));
    }
    fn placeholder(&mut self, tab: &Tab, r: Rect) {
        let cx = (r.x0 + r.x1) / 2;
        let cy = (r.y0 + r.y1) / 2;
        self.badge(Some(tab), tab.url(), &tab.label(), cx, cy - 157, 92);
        self.mid(&tab.label(), cx, cy - 40, r.width() - 96, medium(35, INK));
        self.mid(
            &address::host(tab.url()),
            cx,
            cy + 25,
            r.width() - 90,
            regular(26, MUTED),
        );
        if tab.status == Status::Paused {
            self.mid("Paused", cx, cy + 99, 253, medium(27, PURPLE));
        }
    }

    pub(super) fn expand_tab<E: Engine>(&mut self, a: &Browser<E>, thumbs: &Thumbnails) -> bool {
        let Some(tab) = a.tabs.current() else {
            return false;
        };
        let Some(index) = thumbs.cards.iter().position(|(id, _)| *id == tab.id) else {
            return false;
        };
        let from = thumbs.cards[index].1;
        // The next card covers part of this one. Reveal that edge as it grows,
        // rather than exposing the hidden part of the page on the first frame.
        let edge = thumbs.cards.get(index + 1).map_or(W, |(_, next)| next.x0);
        let progress = a.sheet.value(a.now);
        let t = progress * progress;
        let lerp = |start: i32, end: i32| start + ((end - start) as f32 * t).round() as i32;
        let r = R(
            lerp(from.x0, 0),
            lerp(from.y0, TOP),
            lerp(from.x1, W),
            lerp(from.y1, BOTTOM),
        );
        let radius = lerp(44, 0);
        // Fade the deck, including the row of controls, on the retained canvas.
        // No second screen buffer or live layout is needed during the zoom.
        self.c
            .round_rect_alpha(R(0, TOP, W, H), 0., PAPER, (progress * 2.).min(1.));
        self.c.set_clip(R(0, TOP, lerp(edge, W), BOTTOM));
        if !tab.protected_input
            && let Some(pre) = thumbs
                .live
                .iter()
                .chain(&thumbs.recent)
                .find(|p| p.id == tab.id)
        {
            pre.paint(self.c, r, radius, 0);
        } else {
            self.c.round_rect(r, radius as f32, PAPER);
            self.placeholder(tab, r);
        }
        self.c.reset_clip();
        if t > 0.35 {
            self.toolbar(a, tab);
            self.c
                .round_rect_alpha(R(0, BOTTOM, W, H), 0., PAPER, (1. - t) / 0.65);
        }
        true
    }

    pub(super) fn deck<E: Engine>(
        &mut self,
        a: &Browser<E>,
        wash: &Background,
        thumbs: &mut Thumbnails,
    ) {
        wash.paint(self.c, 0, false);
        self.hit(R(0, TOP, W, H), Action::Dismiss);
        let n = a.tabs.all.len();
        if n == 0 {
            return;
        }
        let pos = a.slide.value(a.now);
        let near = (pos.round() as usize).min(n - 1);
        let lo = near.saturating_sub(1);
        let hi = (near + 1).min(n - 1);
        let cache = &mut thumbs.live;
        cache.retain(|p| {
            a.tabs.all[lo..=hi]
                .iter()
                .any(|t| p.id == t.id && p.revision == t.revision)
        });
        let arrive = a.sheet.value(a.now);
        let mut active_rect = R(0, 0, 0, 0);
        let selected = &a.tabs.all[near];
        for i in lo..=hi {
            let tab = &a.tabs.all[i];
            let offset = i as f32 - pos;
            let dist = offset.abs().min(1.);
            let x = if n == 1 {
                (W - PW as i32) / 2
            } else {
                (127.
                    + if offset < 0. {
                        offset * 112.
                    } else {
                        offset * CARD_STEP as f32
                    }) as i32
            };
            let drop = ((1. - arrive) * 114.) as i32;
            let width = 516 - (dist * 10.) as i32;
            let top = 273 + (dist * 19.) as i32 + drop;
            let r = R(x, top, x + width, 1283 - (dist * 14.) as i32 + drop);
            if !cache.iter().chain(&thumbs.recent).any(|p| p.id == tab.id)
                && let Some(frame) = Preview::capture(a, tab)
            {
                cache.push(frame);
            }
            if i == near {
                active_rect = r;
            }
            let mark = x + 39;
            self.badge(Some(tab), tab.url(), &tab.label(), mark, top - 48, 36);
            if i >= near {
                let w = if i == near {
                    if i + 1 < n { 280 } else { 365 }
                } else {
                    (W - mark - 49).min(320)
                };
                self.left(
                    &tab.label(),
                    mark + 32,
                    top - 48,
                    w,
                    medium(self.size(23), INK),
                );
            }
            self.shadow(r, 44., 0.96);
            self.c.round_rect(r, 44., PAPER);
            if let Some(pre) = cache.iter().chain(&thumbs.recent).find(|p| p.id == tab.id) {
                pre.paint(self.c, r, 44, (dist * 39.) as u32);
                if tab.status == Status::Paused && i == near {
                    let cx = x + width / 2;
                    let cy = r.y1 - 69;
                    self.c
                        .round_rect(R(cx - 104, cy - 34, cx + 77, cy + 34), 34., INK);
                    self.icon(Icon::Pause, cx - 64, cy, 29, WHITE);
                    self.mid("Paused", cx + 8, cy, 113, medium(25, WHITE));
                }
            } else {
                self.placeholder(tab, r);
            }
            thumbs.cards.push((tab.id, r));
            self.hit(r, Action::Center(i));
        }
        let close_x = if near + 1 < n {
            active_rect.x0 + 391
        } else {
            active_rect.x1 - 38
        };
        let close_y = active_rect.y0 - 49;
        self.c
            .circle(close_x as f32, close_y as f32, 26., 0xfffaf8fd);
        self.button(
            Icon::Close,
            close_x,
            close_y,
            27,
            INK,
            Action::Close(selected.id),
        );
        if n <= 7 {
            let mut left = W / 2 - ((n as i32 - 1) * 25 + 30) / 2;
            for i in 0..n {
                let w = if i == a.deck { 30 } else { 10 };
                self.c.round_rect(
                    R(left, 1333, left + w, 1343),
                    5.,
                    if i == a.deck { PURPLE } else { 0xffbdb6d0 },
                );
                left += w + 15;
            }
        } else {
            self.mid(
                &format!("{} of {n}", a.deck + 1),
                W / 2,
                1336,
                248,
                medium(25, MUTED),
            );
        }
        for (x, icon, act) in [
            (215, Icon::Pinbox, Action::Pins),
            (360, Icon::Plus, Action::New),
            (505, Icon::List, Action::List),
        ] {
            let main = icon == Icon::Plus;
            let d = if main { 112 } else { 96 };
            let y = 1447 + (1. - arrive).mul_add(45., 0.) as i32;
            let r = R(x - d / 2, y - d / 2, x + d / 2, y + d / 2);
            if main {
                self.shadow(r, 56., 0.45);
            }
            self.c.circle(
                x as f32,
                y as f32,
                d as f32 / 2.,
                if self.pressed(&act) {
                    LILAC
                } else if main {
                    WHITE
                } else {
                    0xffdad6ee
                },
            );
            self.icon(
                icon,
                x,
                y,
                if main { 54 } else { 40 },
                if main { PRIMARY } else { 0xff4c465d },
            );
            self.hit(r, act);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        profile::Profile,
        web::{Backend, Request},
    };
    use std::time::{Duration, Instant};

    #[test]
    fn strip_previews_match_full_viewport_after_scroll_and_find() {
        let mut app = Browser::new(Backend::new(), Profile::default());
        app.act(Action::Guide);
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy() || app.engine.has_work() {
            app.update(app.now + 1);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        let id = app.tabs.active().unwrap();
        for action in [
            Request::Scroll(130, 410, 0, 268),
            Request::Find("tide".into(), 0),
        ] {
            app.engine.send(id, action);
            app.update(app.now + 1);
            let tab = app.tabs.current().unwrap();
            assert_eq!(tab.status, Status::Ready);
            let mut full = Preview::sample(&app, tab, PAGE_H as usize).unwrap();
            let mut compact = Preview::capture(&app, tab).unwrap();
            for scale in [1, 2] {
                if scale == 2 {
                    full.compact();
                    compact.compact();
                }
                assert_eq!(compact.pixels.len(), PW * PH / (scale * scale));
                assert_eq!(
                    compact
                        .pixels
                        .iter()
                        .zip(&full.pixels)
                        .position(|(a, b)| a != b),
                    None
                );
            }
        }
    }
}
