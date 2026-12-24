//! Size images before the image worker starts. Prefer the original ratio
//! even when CSS supplies a different width or the column is narrow.
use crate::{
    dom::Document,
    style::{Dim, SCALE, Style, VIEWPORT_CSS_HEIGHT},
};

pub(super) fn image_size(
    doc: &Document,
    n: usize,
    s: &Style,
    available: i32,
    vectors: bool,
) -> Option<(i32, i32)> {
    let src = doc.attribute(n, "src")?.trim();
    if src.is_empty() {
        return None;
    }
    let attr = |key| {
        doc.attribute(n, key)?
            .trim()
            .trim_end_matches("px")
            .parse::<f32>()
            .ok()
            .filter(|x| x.is_finite() && *x >= 0. && *x <= 1_000_000.)
            .map(|x| x * SCALE)
    };
    let (w, h) = (attr("width"), attr("height"));
    if matches!((w,h),(Some(a),Some(b)) if a<=4. && b<=4.) {
        return None;
    }
    let cap = available.clamp(1, 720) as f32;
    let max_w = s.max_width.resolve(cap).unwrap_or(cap).min(cap);
    let max_h = s
        .max_height
        .resolve(VIEWPORT_CSS_HEIGHT * SCALE)
        .unwrap_or(900.)
        .min(900.);
    let css_w = s.width.resolve(cap).or(w);
    // As with the stock block layout, this pass has no definite parent
    // height. Treat percentage height as auto instead of stretching a logo
    // to an entire screen when the header requests height:100%.
    let css_h = match s.height {
        Dim::Percent(_) => None,
        height => height.resolve(VIEWPORT_CSS_HEIGHT * SCALE),
    };
    let svg = src.starts_with("data:image/svg+xml")
        || src
            .split(['?', '#'])
            .next()?
            .to_ascii_lowercase()
            .ends_with(".svg");
    if svg && !vectors {
        return None;
    }
    let view_box = doc
        .attribute(n, "viewBox")
        .or_else(|| doc.attribute(n, "viewbox"))
        .and_then(|v| {
            let mut dims = v
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|x| !x.is_empty())
                .skip(2);
            let x = dims.next()?.parse::<f32>().ok()?;
            let y = dims.next()?.parse::<f32>().ok()?;
            (x.is_finite() && y.is_finite() && x > 0. && y > 0.).then_some((x / y).clamp(0.02, 50.))
        });
    let ratio = match (w, h) {
        (Some(x), Some(y)) if x > 0. && y > 0. => x / y,
        _ if svg => view_box.unwrap_or(1.),
        _ => 16. / 9.,
    };
    let width = css_w
        .or_else(|| css_h.or(h).map(|v| v * ratio))
        .unwrap_or(if svg { s.font_size * ratio } else { max_w });
    let ratio = s.extra.as_ref().and_then(|e| e.ratio).unwrap_or(ratio);
    let height = css_h.unwrap_or(width / ratio);
    if width <= 0. || height <= 0. || max_w <= 0. || max_h <= 0. {
        return None;
    }
    let fit = (max_w / width).min(max_h / height).min(1.);
    Some((
        (width * fit).round().max(1.) as i32,
        (height * fit).round().max(1.) as i32,
    ))
}

#[test]
fn photo_ratio_and_css_caps() {
    crate::register_names();
    let d = crate::dom::parse(
        r#"<img width="1600" height="800" src="a.webp" style="width:100%;max-width:250px;height:auto">"#,
    );
    let n = d.find(1, "img").unwrap();
    let styles = crate::style::compute(&d, &crate::style::Sheet::from_document(&d, &[]));
    assert_eq!(image_size(&d, n, &styles[n], 640, true), Some((500, 250)));
    let mut percent = styles[n].clone();
    percent.height = Dim::Percent(100.);
    assert_eq!(image_size(&d, n, &percent, 640, true), Some((500, 250)));
}
