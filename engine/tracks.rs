//! One bounded Taffy tree per CSS grid or flex container. Violet retains
//! the DOM, text shaping and painting. Only immediate children enter Taffy.
use crate::style::{self, Dim, Style as Css};
use taffy::prelude::*;

fn number(s: &str) -> Option<f32> {
    s.trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0. && *n <= 4096.)
}
fn track(t: &str, em: f32) -> Option<TrackSizingFunction> {
    let px = |s: &str| style::track_length(s, em).filter(|n| (0.0..=4096.).contains(n));
    if let Some(args) = t.strip_prefix("minmax(").and_then(|s| s.strip_suffix(')')) {
        let (lo, hi) = args.split_once(',')?;
        let hi = hi.trim();
        let min = if lo.trim() == "auto" {
            auto()
        } else {
            length(px(lo.trim())?)
        };
        let max = if let Some(n) = hi.strip_suffix("fr") {
            fr(number(n)?)
        } else if hi == "auto" {
            auto()
        } else {
            length(px(hi)?)
        };
        return Some(minmax(min, max));
    }
    if let Some(n) = t.strip_suffix("fr") {
        return Some(flex(number(n)?));
    }
    if let Some(n) = t.strip_suffix('%') {
        return Some(percent(number(n)? / 100.));
    }
    if t == "auto" {
        return Some(auto());
    }
    Some(length(px(t)?))
}

pub fn auto_columns(text: &str, em: f32) -> Option<(f32, bool)> {
    let (count, template) = text
        .strip_prefix("repeat(")?
        .strip_suffix(')')?
        .split_once(',')?;
    if !matches!(count.trim(), "auto-fit" | "auto-fill") {
        return None;
    }
    let min = template.trim().strip_prefix("minmax(")?.split_once(',')?.0;
    Some((
        style::track_length(min, em)?.max(1.),
        count.trim() == "auto-fit",
    ))
}

pub fn parse(text: &str, em: f32) -> Option<Vec<TrackSizingFunction>> {
    if text == "none" {
        return Some(Vec::new());
    }
    let mut result = vec![];
    for word in style::track_tokens(text) {
        if let Some(args) = word
            .strip_prefix("repeat(")
            .and_then(|s| s.strip_suffix(')'))
        {
            let (count, values) = args.split_once(',')?;
            let values = style::track_tokens(values);
            let count = match count.trim() {
                "auto-fit" | "auto-fill" => {
                    if values.len() != 1 {
                        return None;
                    }
                    auto_columns(text, em)?;
                    1
                }
                n => n.parse::<usize>().ok()?,
            };
            if values.is_empty()
                || !(1..=16).contains(&count)
                || result.len() + values.len() * count > 16
            {
                return None;
            }
            for _ in 0..count {
                for &v in &values {
                    result.push(track(v, em)?);
                }
            }
        } else {
            result.push(track(word, em)?);
        }
        if result.len() > 16 {
            return None;
        }
    }
    Some(result)
}

fn aligned(a: style::AlignItems) -> AlignItems {
    match a {
        style::AlignItems::Start => AlignItems::Start,
        style::AlignItems::End => AlignItems::End,
        style::AlignItems::Center => AlignItems::Center,
        style::AlignItems::Stretch => AlignItems::Stretch,
    }
}

pub struct Plan {
    tree: TaffyTree<()>,
    root: NodeId,
    ids: Vec<NodeId>,
    space: Size<AvailableSpace>,
}
impl Plan {
    pub fn new(css: &Css, w: i32, items: &[(&Css, (i32, i32))]) -> Option<Self> {
        let width = w as f32;
        let extra = css.extra.as_deref();
        let grid = extra.is_some_and(|x| x.grid);
        let mut tree = TaffyTree::with_capacity(items.len() + 1);
        let mut ids = Vec::new();
        let mut columns = extra.map(|x| x.columns.clone()).unwrap_or_default();
        if let Some((min, fit)) = extra.and_then(|e| e.auto_columns) {
            let available = ((width + css.column_gap) / (min + css.column_gap))
                .floor()
                .clamp(1., 16.) as usize;
            let count = if fit {
                available.min(items.len())
            } else {
                available
            };
            columns.resize(count, columns.first()?.clone());
        }
        if grid && columns.is_empty() {
            columns.push(flex(1_f32));
        }
        let mut minimum = 0.;
        for &(s, (lo, hi)) in items {
            let data = s.extra.as_deref();
            let mut item = Style {
                align_self: data.and_then(|e| e.align_self).map(aligned),
                ..Style::default()
            };
            if grid {
                let justify = data
                    .and_then(|e| e.justify_self)
                    .or_else(|| extra.and_then(|e| e.justify_items));
                if let Some(a) = justify.filter(|a| *a != style::AlignItems::Stretch) {
                    item.justify_self = Some(aligned(a));
                    let natural = s.width.resolve(width).unwrap_or(hi.max(lo) as f32);
                    item.size.width = length(natural.clamp(1., width));
                    item.max_size.width = percent(1_f32);
                }
            }
            if let Some(data) = s.extra.as_deref()
                && grid
            {
                let count = columns.len() as u16;
                item.grid_column = span(data.span.clamp(1, count));
                item.grid_row = span(data.row_span.clamp(1, 16));
            }
            if !grid {
                // measure() includes horizontal margins, borders and padding.
                // Do not add per-item rounding slack here. A nested flex row
                // has exactly its measured width, including generated icons.
                let natural = hi.max(lo).min(w) as f32;
                let base = s
                    .flex_basis
                    .resolve(width)
                    .or_else(|| {
                        s.width
                            .resolve(width)
                            .map(|w| (w + s.margin_left + s.margin_right).max(natural))
                    })
                    .unwrap_or(natural)
                    .clamp(0., width);
                let min = s
                    .min_width
                    .resolve(width)
                    .unwrap_or(lo as f32)
                    .clamp(0., width);
                minimum += min;
                item.min_size.width = length(min);
                item.max_size.width =
                    length(s.max_width.resolve(width).unwrap_or(width).min(width));
                item.flex_basis = length(base);
                item.flex_grow = s.flex_grow;
                item.flex_shrink = s.flex_shrink;
            }
            ids.push(tree.new_leaf(item).ok()?);
        }
        use style::{AlignItems as A, FlexDirection as F, JustifyContent as J};
        let wrap = css.flex_wrap
            || minimum + css.column_gap * items.len().saturating_sub(1) as f32 > width;
        let parent = Style {
            display: if grid { Display::Grid } else { Display::Flex },
            size: Size {
                width: length(width),
                height: auto(),
            },
            min_size: Size {
                width: auto(),
                height: match css.height {
                    Dim::Px(h) => length(h.clamp(0., 1368.)),
                    _ => auto(),
                },
            },
            grid_template_columns: columns,
            grid_template_rows: extra.map(|x| x.rows.clone()).unwrap_or_default(),
            gap: Size {
                width: length(css.column_gap),
                height: length(css.row_gap),
            },
            flex_wrap: if wrap {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            },
            flex_direction: if css.flex_direction == F::RowReverse {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            align_items: Some(match css.align_items {
                A::Start => AlignItems::Start,
                A::End => AlignItems::End,
                A::Center => AlignItems::Center,
                A::Stretch => AlignItems::Stretch,
            }),
            justify_content: Some(match css.justify_content {
                J::Start => JustifyContent::FlexStart,
                J::End => JustifyContent::FlexEnd,
                J::Center => JustifyContent::Center,
                J::SpaceBetween => JustifyContent::SpaceBetween,
                J::SpaceEvenly => JustifyContent::SpaceEvenly,
                J::SpaceAround => JustifyContent::SpaceAround,
            }),
            ..Default::default()
        };
        let root = tree.new_with_children(parent, &ids).ok()?;
        let space = Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::MaxContent,
        };
        tree.compute_layout(root, space).ok()?;
        Some(Self {
            tree,
            root,
            ids,
            space,
        })
    }

    pub fn cell(&self, index: usize) -> (i32, i32, i32, i32) {
        let cell = self.tree.layout(self.ids[index]).expect("owned node");
        (
            cell.location.x as i32,
            cell.location.y as i32,
            cell.size.width as i32,
            cell.size.height as i32,
        )
    }

    pub fn finish(&mut self, heights: &[i32]) -> i32 {
        for (&id, &height) in self.ids.iter().zip(heights) {
            let mut style = self.tree.style(id).expect("owned node").clone();
            style.min_size.height = length(height.max(0) as f32);
            self.tree.set_style(id, style).expect("owned node");
        }
        self.tree
            .compute_layout(self.root, self.space)
            .expect("owned tree");
        self.tree.layout(self.root).expect("root").size.height as i32
    }
}
