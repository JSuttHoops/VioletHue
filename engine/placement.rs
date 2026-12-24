// Included inside layout so placed children reuse native shaping and paint.
use crate::style::Placement;

fn paint_mask(c: &mut Canvas, iw: u32, ih: u32, pixels: &[u32], dst: Rect, color: u32) {
    if dst.is_empty() || iw == 0 || ih == 0 || pixels.len() < iw as usize * ih as usize {
        return;
    }
    let vis = dst.intersect(c.clip());
    for y in vis.y0..vis.y1 {
        let row = ((y - dst.y0) as usize * ih as usize / dst.height() as usize) * iw as usize;
        for x in vis.x0..vis.x1 {
            let offset = row + (x - dst.x0) as usize * iw as usize / dst.width() as usize;
            let a = pixels[offset] >> 24;
            if a != 0 {
                let p = &mut c.px[y as usize * c.w + x as usize];
                *p = if a == 255 {
                    color
                } else {
                    mix_w(*p, color, (a * 256) / 255)
                };
            }
        }
    }
}

// Center-crop in the existing sampler. No intermediate image allocation.
fn paint_cover(c: &mut Canvas, iw: u32, ih: u32, pixels: &[u32], dst: Rect) {
    if iw == 0 || ih == 0 || dst.is_empty() {
        return;
    }
    let scale = (dst.width() as f32 / iw as f32).max(dst.height() as f32 / ih as f32);
    let (w, h) = (
        (iw as f32 * scale).ceil() as i32,
        (ih as f32 * scale).ceil() as i32,
    );
    let x = dst.x0 + (dst.width() - w) / 2;
    let y = dst.y0 + (dst.height() - h) / 2;
    let clip = c.clip();
    c.set_clip(dst.intersect(clip));
    blit_slice(c, iw, ih, pixels, Rect::new(x, y, x + w, y + h));
    c.set_clip(clip);
}
fn collapse(a: i32, b: i32) -> i32 {
    a.max(b).max(0) + a.min(b).min(0)
}
#[derive(Clone, Copy, Debug)]
struct Mark(usize, usize, usize, usize, usize);
#[derive(Debug)]
struct Pin {
    first: Mark,
    end: Mark,
    origin: i32,
    height: i32,
    top: Option<i32>,
    bottom: Option<i32>,
    limit: Option<i32>,
    sticky: bool,
    dy: i32,
}

impl Layout {
    // Refer to the middle stroke, which moves with flex, inline and sticky
    // placement. Never cache a second set of pre-scroll coordinates.
    pub fn menu_at(&self, x: i32, y: i32) -> Option<usize> {
        self.menu_items.iter().rev().find_map(|&(index, menu)| {
            let Item::Fill { r, .. } = self.items.get(index)? else {
                return None;
            };
            let cx = (r.x0 + r.x1) / 2;
            let cy = (r.y0 + r.y1) / 2;
            Rect::new(cx - 38, cy - 38, cx + 38, cy + 38)
                .contains(x, y)
                .then_some(menu as usize)
        })
    }
    // Pinned paint and hit boxes move by the same delta. The common path
    // with no pinned content has no per-scroll allocation or document walk.
    pub fn place_pinned(&mut self, y: i32, height: i32) {
        for pin in &mut self.pinned {
            let target = if pin.sticky {
                pin.origin
                    .max(y + pin.top.unwrap_or(0))
                    .min(pin.limit.unwrap_or(i32::MAX))
            } else {
                y + pin
                    .top
                    .unwrap_or_else(|| pin.bottom.map_or(pin.origin, |b| height - b - pin.height))
            };
            let dy = target - pin.origin - pin.dy;
            if dy == 0 {
                continue;
            }
            pin.dy += dy;
            let (a, b) = (pin.first, pin.end);
            for item in &mut self.items[a.0..b.0] {
                match item {
                    Item::Fill { r, .. } => *r = r.offset(0, dy),
                    Item::Text { baseline, .. } => *baseline += dy,
                    Item::Dot { cy, .. } => *cy += dy,
                }
            }
            for (r, _) in &mut self.links[a.1..b.1] {
                *r = r.offset(0, dy);
            }
            for slot in &mut self.images[a.2..b.2] {
                slot.rect = slot.rect.offset(0, dy);
            }
            for form in &mut self.forms[a.3..b.3] {
                form.rect = form.rect.offset(0, dy);
            }
        }
    }
    pub fn hit_link(&self, x: i32, y: i32) -> Option<&(Rect, String)> {
        self.pinned
            .iter()
            .rev()
            .flat_map(|p| self.links[p.first.1..p.end.1].iter())
            .chain(self.links.iter().rev())
            .find(|(r, _)| r.contains(x, y))
    }
    fn paint_order(&self) -> impl Iterator<Item = usize> + '_ {
        let mut pin = 0;
        (0..self.items.len())
            .filter(move |&idx| {
                while pin < self.pinned.len() && idx >= self.pinned[pin].end.0 {
                    pin += 1;
                }
                self.pinned.get(pin).is_none_or(|p| idx < p.first.0)
            })
            .chain(self.pinned.iter().flat_map(|p| p.first.0..p.end.0))
    }
}

impl Builder<'_> {
    fn mark(&self) -> Mark {
        Mark(
            self.out.items.len(),
            self.out.links.len(),
            self.out.images.len(),
            self.out.forms.len(),
            self.anchors.len(),
        )
    }
    fn shift(&mut self, a: Mark, b: Mark, x: i32, y: i32) {
        for anchor in &self.anchors[a.4..b.4] {
            if let Some(top) = self.out.anchors.get_mut(*anchor) {
                *top += y;
            }
        }
        for pin in self
            .out
            .pinned
            .iter_mut()
            .rev()
            .take_while(|p| p.first.0 >= a.0)
        {
            if pin.end.0 <= b.0 {
                pin.origin += y;
                if let Some(limit) = &mut pin.limit {
                    *limit += y;
                }
            }
        }
        self.shift_output_range((a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3), x, y);
    }
    fn block(
        &mut self,
        node: usize,
        x: i32,
        width: i32,
        y: i32,
        link: Option<usize>,
        depth: usize,
    ) -> i32 {
        let s = &self.styles[node];
        if let Some(menu) = s.menu() {
            if s.display == Display::None || depth >= MAX_LAYOUT_DEPTH {
                return y;
            }
            let cx = x + width.clamp(0, 76) / 2;
            for dy in [-12, 0, 12] {
                let cy = y + 38 + dy;
                let idx = self.out.items.len();
                if dy == 0 {
                    self.out.menu_items.push((idx, menu));
                }
                self.out.round_radii.insert(idx, 2.);
                self.out.items.push(Item::Fill {
                    r: Rect::new(cx - 21, cy - 2, cx + 21, cy + 2),
                    color: s.color,
                });
            }
            return y + 76;
        }
        let Some(e) = s.extra.as_ref().filter(|e| e.position != Placement::Flow) else {
            return self.normal_block(node, x, width, y, link, depth);
        };
        if s.display == Display::None || depth >= MAX_LAYOUT_DEPTH {
            return y;
        }
        let mode = e.position;
        let parent = self.container;
        let viewport = Rect::new(0, 0, 720, 1368);
        let fill_image = mode == Placement::Absolute
            && self.d.name(node) == "img"
            && matches!(s.height, Dim::Percent(_) | Dim::Auto)
            && matches!(s.width,Dim::Percent(n) if n>=90.);
        let area = if fill_image {
            // Prefer the direct parent's definite size or aspect ratio over
            // an unrelated positioned ancestor for full-width fill images.
            let wrapper = &self.styles[self.d.node(node).parent];
            let defined = match wrapper.height {
                Dim::Px(h) => Some(h),
                _ => None,
            };
            let h = defined
                .or_else(|| {
                    wrapper
                        .extra
                        .as_ref()
                        .and_then(|e| e.ratio)
                        .map(|ratio| width as f32 / ratio)
                })
                .unwrap_or(0.)
                .clamp(0., 1368.) as i32;
            Rect::new(x, y, x + width, y + h)
        } else if mode == Placement::Fixed {
            viewport
        } else {
            parent.unwrap_or(viewport)
        };
        let outside = matches!(mode, Placement::Absolute | Placement::Fixed);
        let [top, right, bottom, left] = std::array::from_fn(|i| {
            e.offsets[i].map(|val| {
                val.resolve(if i % 2 == 0 {
                    area.height()
                } else {
                    area.width()
                })
            })
        });
        let bw = if outside {
            let room = (area.width() - left.unwrap_or(0) - right.unwrap_or(0)).clamp(1, 720);
            self.resolve_box_width(s, room)
        } else {
            self.resolve_box_width(s, width)
        };
        let bx = if outside
            && s.margin_left_auto
            && s.margin_right_auto
            && let (Some(l), Some(r)) = (left, right)
        {
            area.x0 + l + (area.width() - l - r - bw).max(0) / 2
        } else if outside {
            left.map_or_else(|| right.map_or(x, |r| area.x1 - r - bw), |l| area.x0 + l)
        } else {
            x + s.margin_left.round() as i32
        };
        let by = if outside {
            top.map_or(y, |t| area.y0 + t)
        } else {
            y - self.margin + collapse(self.margin, s.margin_top.round() as i32)
        };
        // A relative element's percentage height needs its direct parent's
        // definite content height. The nearest positioned ancestor can be
        // the entire viewport, even inside a very short toolbar.
        let basis = if outside {
            Some(area.height() as f32)
        } else {
            let p = self.d.node(node).parent;
            match self.styles[p].height {
                Dim::Px(h) => Some(h),
                _ => None,
            }
        };
        let h = match s.height {
            Dim::Percent(_) => basis.and_then(|h| s.height.resolve(h)),
            _ => s.height.resolve(area.height() as f32),
        }
        .or_else(|| e.ratio.map(|r| bw as f32 / r))
        .unwrap_or_default()
        .max(s.min_height.resolve(basis.unwrap_or(0.)).unwrap_or(0.))
        .clamp(0., 8192.) as i32;
        self.container = Some(Rect::new(bx, by, bx + bw, by + h));
        let first = self.mark();
        let saved = self.margin;
        if outside {
            self.margin = 0;
        }
        let end = if outside {
            let prev = self.assigned;
            self.assigned = Some(node);
            let end = self.normal_block(node, bx, bw, by, link, depth);
            self.assigned = prev;
            end
        } else {
            self.normal_block(node, x, width, y, link, depth)
        };
        self.container = parent;
        let last = self.mark();
        let height = (end - by).max(0);
        if outside {
            self.margin = saved;
        }
        if mode == Placement::Relative {
            self.shift(
                first,
                last,
                left.unwrap_or(-right.unwrap_or(0)),
                top.unwrap_or(-bottom.unwrap_or(0)),
            );
        } else if mode == Placement::Absolute
            && top.is_none()
            && let Some(b) = bottom
        {
            self.shift(first, last, 0, area.y1 - b - end);
        } else if (mode == Placement::Fixed || mode == Placement::Sticky && top.is_some())
            && first.0 < last.0
            && self.out.pinned.len() < 32
            && self.out.pinned.last().is_none_or(|p| p.end.0 <= first.0)
        {
            self.out.pinned.push(Pin {
                first,
                end: last,
                origin: by,
                height,
                top,
                bottom,
                limit: None,
                sticky: mode == Placement::Sticky,
                dy: 0,
            });
        }
        // A fill image cannot resolve 100% height inside an auto-height
        // wrapper. Reserve its intrinsic size so the caption stays below.
        let reserve = mode == Placement::Absolute
            && self.d.name(node) == "img"
            && matches!(s.height, Dim::Percent(_) | Dim::Auto)
            && (fill_image || parent.is_none() || area.height() == 0)
            && bw >= width / 2
            && height >= (s.font_size * 2.) as i32;
        if reserve {
            y.max(end)
        } else if outside {
            y
        } else {
            end
        }
    }

    fn tracks(
        &mut self,
        node: usize,
        s: &Style,
        x: i32,
        width: i32,
        y: i32,
        link: Option<usize>,
        depth: usize,
    ) -> Option<i32> {
        let grid = s.extra.as_ref().is_some_and(|e| e.grid);
        if !grid && !s.is_flex() {
            return None;
        }
        if depth >= MAX_LAYOUT_DEPTH || width <= 0 || self.d.node(node).children.len() > 512 {
            return None;
        }
        let mut children = Vec::new();
        let mut outside = Vec::new();
        for &c in &self.d.node(node).children {
            if self.styles[c].display == Display::None {
                continue;
            }
            match &self.d.node(c).kind {
                Kind::Element { .. } if self.styles[c].out_of_flow => outside.push(c),
                Kind::Element { .. } => children.push(c),
                Kind::Text(t) if !t.trim().is_empty() => {
                    if grid
                        || matches!(
                            s.flex_direction,
                            FlexDirection::Column | FlexDirection::ColumnReverse
                        )
                    {
                        return None;
                    }
                    children.push(c);
                }
                _ => (),
            }
        }
        if children.is_empty() || children.len() > 128 {
            return None;
        }
        children.sort_by_key(|&c| self.styles[c].extra.as_ref().map_or(0, |e| e.order));
        let saved = self.assigned;
        let mut bottom = y;
        if !grid
            && matches!(
                s.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        {
            if s.flex_direction == FlexDirection::ColumnReverse {
                children.reverse();
            }
            for (i, &c) in children.iter().enumerate() {
                self.margin = 0;
                if i > 0 {
                    bottom += s.row_gap.round() as i32;
                }
                let child = &self.styles[c];
                let w = self.resolve_box_width(child, width);
                let dx = match child
                    .extra
                    .as_ref()
                    .and_then(|e| e.align_self)
                    .unwrap_or(s.align_items)
                {
                    AlignItems::Center => (width - w) / 2,
                    AlignItems::End => width - w,
                    _ => 0,
                };
                bottom = self.block(c, x + dx, width, bottom, link, depth + 1);
            }
        } else {
            let mut items = Vec::with_capacity(children.len());
            for &c in &children {
                let align = self.styles[c]
                    .extra
                    .as_ref()
                    .and_then(|e| e.justify_self)
                    .or_else(|| s.extra.as_ref().and_then(|e| e.justify_items));
                let measure = if grid && matches!(align, None | Some(AlignItems::Stretch)) {
                    (0, 0)
                } else {
                    self.measure(c, depth + 1)
                };
                items.push((&self.styles[c], measure));
            }
            let mut parent = s.clone();
            // Keep adjacent links tappable and separate wrapped byline
            // labels when the author resets the gap to zero.
            if !grid
                && children.len() > 1
                && parent.column_gap == 0.
                && (!s.extra.as_ref().is_some_and(|e| e.explicit_gap)
                    || (s.flex_wrap
                        && children.windows(2).any(|w| {
                            matches!(
                                (self.d.name(w[0]), self.d.name(w[1])),
                                ("span", "a") | ("a", "span")
                            )
                        })))
                && children.iter().all(|&c| {
                    matches!(
                        self.styles[c].display,
                        Display::Inline | Display::InlineFlex | Display::Flex
                    ) && self.d.name(c) != "img"
                })
            {
                // Stock hit rectangles add six pixels on each side.
                let adjacent_links = children
                    .windows(2)
                    .any(|w| w.iter().all(|&c| self.d.name(c) == "a"));
                parent.column_gap = (s.font_size * 0.32).max(if adjacent_links { 18. } else { 7. });
            }
            let definite = self.container.filter(|_| {
                s.extra
                    .as_ref()
                    .is_some_and(|e| e.position != Placement::Flow)
            });
            if matches!(parent.height, Dim::Percent(_))
                && let Some(area) = definite
                && area.height() > 0
            {
                parent.height = Dim::Px(area.height() as f32);
            }
            let mut plan = crate::tracks::Plan::new(&parent, width, &items)?;
            let mut marks = Vec::with_capacity(children.len());
            let mut heights = Vec::with_capacity(children.len());
            for (i, &c) in children.iter().enumerate() {
                let (dx, _, w, _) = plan.cell(i);
                let dx = dx.clamp(0, width - 1);
                let first = self.mark();
                self.margin = 0;
                self.assigned = Some(c);
                let cw = w.clamp(1, width - dx);
                // Anonymous text runs in rows participate in the same width
                // calculation as adjacent generated boxes.
                let h = if matches!(self.d.node(c).kind, Kind::Text(_)) {
                    let mut run = Vec::new();
                    self.collect(c, link, &mut run, depth + 1);
                    self.lines(run, x + dx, cw, y, s.align, depth + 1)
                } else {
                    self.block(c, x + dx, cw, y, link, depth + 1)
                } - y;
                heights.push(h);
                marks.push((first, self.mark(), dx));
            }
            bottom += plan.finish(&heights);
            for (i, (a, b, dx)) in marks.into_iter().enumerate() {
                let (tx, ty, _, height) = plan.cell(i);
                self.shift(a, b, tx.clamp(0, width - 1) - dx, ty);
                bottom = bottom.max(y + ty + heights[i]);
                if height > heights[i]
                    && self.styles[children[i]].background.is_some()
                    && a.0 < b.0
                    && let Item::Fill { r, .. } = &mut self.out.items[a.0]
                {
                    r.y1 += height - heights[i];
                }
            }
        }
        self.assigned = saved;
        self.margin = 0;
        for c in outside {
            let a = self.mark();
            self.block(c, x, width, y, link, depth + 1);
            let b = self.mark();
            if !grid
                && s.align_items == AlignItems::Center
                && self.styles[c].extra.as_ref().is_some_and(|e| {
                    e.position == Placement::Absolute
                        && e.offsets[0].is_none()
                        && e.offsets[2].is_none()
                })
            {
                let end = self.out.items[a.0..b.0]
                    .iter()
                    .map(|it| match it {
                        Item::Fill { r, .. } => r.y1,
                        Item::Text { baseline, .. } => *baseline,
                        Item::Dot { cy, .. } => *cy,
                    })
                    .max()
                    .unwrap_or(y);
                self.shift(a, b, 0, ((bottom - end) / 2).max(0));
            }
        }
        Some(bottom)
    }
}
