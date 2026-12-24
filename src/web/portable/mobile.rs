//! Mobile presentation for external HTML. Keep bundled pages and the
//! Reader's chosen metrics outside the web font normalization pass.
use super::{
    W, codecs,
    dom::{self, Document, Kind},
    style::{Dim, Display, SCALE, Style},
};
use crate::address::LIMIT;
use std::fmt::Write;

// Select one width candidate for this 2x display. Commas are legal in
// URLs (e.g. resize=430,269), so read the URL before looking for a comma.
fn responsive_source(mut list: &str, target: u32) -> Option<&str> {
    let mut best = None;
    let mut score = u32::MAX;
    for _ in 0..48 {
        list = list.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        let Some(i) = list.find(|c: char| c.is_ascii_whitespace()) else {
            break;
        };
        let (url, tail) = list.split_at(i);
        if url.ends_with(',') {
            list = tail;
            continue;
        }
        let (descriptor, rest) = tail.split_once(',').unwrap_or((tail, ""));
        list = rest;
        let Some(width) = descriptor
            .trim()
            .strip_suffix('w')
            .and_then(|w| w.parse::<u32>().ok())
        else {
            continue;
        };
        if !(1..=1440).contains(&width) || url.len() > LIMIT || url.starts_with("data:") {
            continue;
        }
        let distance = width.abs_diff(target);
        if distance < score {
            best = Some(url);
            score = distance;
        }
    }
    best
}

pub(super) fn choose_sources(d: &mut Document) {
    for n in 1..=d.nodes.len() {
        if d.name(n) != "img" {
            continue;
        }
        let target = d
            .attribute(n, "width")
            .and_then(|w| w.parse::<u32>().ok())
            .map_or(W as u32, |w| w.clamp(1, 360) * 2);
        let candidate = d
            .attribute(n, "srcset")
            .or_else(|| d.attribute(n, "data-srcset"))
            .and_then(|value| responsive_source(value, target))
            .or_else(|| {
                let src = d.attribute(n, "src").unwrap_or("").trim();
                if !src.is_empty() && !src.starts_with("data:") {
                    return None;
                }
                d.attribute(n, "data-src")
                    .or_else(|| d.attribute(n, "data-original"))
            });
        let Some(src) = candidate.filter(|s| s.len() <= LIMIT).map(str::to_owned) else {
            continue;
        };
        if let Kind::Element { attributes, .. } = &mut d.nodes[n - 1].kind {
            attributes.retain(|(k, _)| k != "src");
            attributes.push(("src".into(), src));
        }
    }
}

// Serialize only simple shapes. The worker validates the SVG before rendering.
// Hard limits avoid storing whole sprite sheets in layout and image jobs.
fn inline(d: &Document, n: usize, xml: &mut String, depth: u8) -> Option<()> {
    if depth > 10 || xml.len() > LIMIT {
        return None;
    }
    let Kind::Element {
        name, attributes, ..
    } = &d.node(n).kind
    else {
        return Some(());
    };
    if !matches!(
        name.as_str(),
        "svg" | "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "g"
    ) {
        return Some(());
    }
    write!(xml, "<{name}").ok()?;
    if depth == 0 {
        xml.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    for (k, v) in attributes {
        if !matches!(
            k.as_str(),
            "viewBox"
                | "viewbox"
                | "fill"
                | "fill-rule"
                | "stroke"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "stroke-width"
                | "d"
                | "opacity"
                | "points"
                | "transform"
                | "x"
                | "y"
                | "x1"
                | "x2"
                | "y1"
                | "y2"
                | "cx"
                | "cy"
                | "rx"
                | "ry"
                | "r"
                | "width"
                | "height"
        ) {
            continue;
        }
        if v.len() + xml.len() > LIMIT || v.contains(['"', '<', '&']) {
            return None;
        }
        let key = if k == "viewbox" { "viewBox" } else { k };
        write!(xml, " {key}=\"{v}\"").ok()?;
    }
    xml.push('>');
    for &child in &d.node(n).children {
        inline(d, child, xml, depth + 1)?;
    }
    write!(xml, "</{name}>").ok()?;
    Some(())
}

pub(super) fn prepare(d: &mut Document) {
    let mut remaining = 64 * 1024;
    for n in 1..=d.nodes.len() {
        if let Kind::Text(t) = &mut d.nodes[n - 1].kind {
            if t.contains('\u{feff}') {
                t.retain(|c| c != '\u{feff}');
            }
            continue;
        }
        if d.name(n) != "svg" || remaining == 0 {
            continue;
        }
        let mut key = codecs::INLINE.to_owned();
        if inline(d, n, &mut key, 0).is_none()
            || key.len() > LIMIT.min(remaining)
            || !["<path", "<circle", "<rect", "<line", "<poly", "<ellipse"]
                .iter()
                .any(|shape| key.contains(shape))
        {
            continue;
        }
        remaining -= key.len();
        let node = &mut d.nodes[n - 1];
        if let Kind::Element {
            name, attributes, ..
        } = &mut node.kind
        {
            *name = "img".into();
            attributes.retain(|(k, _)| k != "src");
            attributes.push(("src".into(), key));
            node.children.clear();
        }
    }
}

// Script-only buttons cannot submit anything. Keep controls associated
// with real forms and links, including forms outside their visual header.
fn inert_button(doc: &Document, n: usize) -> bool {
    if doc.attribute(n, "form").is_some() {
        return false;
    }
    let mut p = doc.node(n).parent;
    while p != 0 {
        match doc.name(p) {
            "form" | "a" => return false,
            _ => p = doc.node(p).parent,
        }
    }
    doc.find(n, "a").is_none()
}

pub(super) fn adjust(d: &Document, styles: &mut [Style]) {
    let mut stack = vec![(dom::DOCUMENT, 36.0, 0.0)];
    let mut banners = std::collections::HashSet::new();
    let mut last_photo = None;
    let mut visible = Vec::new();
    while let Some((n, inherited_cap, inherited_min)) = stack.pop() {
        let tag = d.name(n);
        let s = &mut styles[n];
        if s.display == Display::None {
            continue;
        }
        if tag == "img"
            && let Some(src) = d.attribute(n, "src")
        {
            // Some responsive headers have a separate copy of the same
            // full-width wordmark for each breakpoint and sticky bar.
            if src.starts_with(codecs::INLINE) && d.attribute(n, "width") == Some("100%") {
                if !banners.insert(src) {
                    s.display = Display::None;
                    continue;
                }
                s.width = Dim::Px(300.);
                s.height = Dim::Auto;
                s.max_height = Dim::Px(88.);
            } else if !src.starts_with("data:") && d.attribute(n, "sizes").is_some() {
                if last_photo == Some(src) {
                    s.display = Display::None;
                    continue;
                }
                last_photo = Some(src);
            }
        }
        if matches!(&d.node(n).kind,Kind::Text(t) if !t.trim().is_empty()) {
            last_photo = None;
        }
        let assistive = d.attribute(n, "class").is_some_and(|c| {
            c.split_whitespace().any(|t| {
                matches!(
                    t,
                    "screen-reader-text" | "visually-hidden" | "sr-only" | "screen-reader-only"
                )
            })
        });
        if assistive
            || (s.out_of_flow
                && matches!(s.width,Dim::Px(w) if w<=SCALE)
                && matches!(s.height,Dim::Px(h) if h<=SCALE)
                && (s.margin_left < 0. || s.margin_top < 0.))
            || (tag == "button" && inert_button(d, n))
            || (s.visibility_hidden
                && (matches!(tag, "img" | "button" | "input" | "select" | "textarea")
                    || !d.is_element(n) && n != dom::DOCUMENT))
            || (s.out_of_flow && d.attribute(n, "aria-hidden") == Some("true"))
            || (s.overflow_hidden && matches!(s.height,Dim::Px(h) if h==0.))
        {
            s.display = Display::None;
            continue;
        }
        let (cap, min) = match tag {
            "h1" => (36., 20.),
            "h2" => (30., 18.),
            "h3" | "h4" => (25., 16.),
            "p" | "blockquote" => (21., 14.),
            "body" | "article" | "main" | "section" | "ul" | "ol" => (22., 0.),
            "small" | "sup" | "sub" | "code" | "pre" => (inherited_cap, 0.),
            _ => (inherited_cap, inherited_min),
        };
        s.font_size = s.font_size.clamp(min * SCALE, cap * SCALE);
        if s.is_block() && matches!(s.min_width,Dim::Px(w) if w>W as f32) {
            s.min_width = Dim::Auto;
        }
        if matches!(
            tag,
            "body" | "main" | "article" | "section" | "div" | "nav" | "header"
        ) {
            if matches!(s.width,Dim::Px(w) if w>W as f32) {
                s.width = Dim::Auto;
            }
            if s.padding_left + s.padding_right > W as f32 * 0.4 {
                s.padding_left = s.padding_left.min(32.);
                s.padding_right = s.padding_right.min(32.);
            }
        }
        visible.push(n);
        stack.extend(d.node(n).children.iter().rev().map(|&c| (c, cap, min)));
    }
    // Tree order matters: the HTML parser can move children after inserting
    // them. Propagate visible content through arbitrary nested wrappers.
    let mut content = vec![false; styles.len()];
    for n in visible.into_iter().rev() {
        let tag = d.name(n);
        let s = &styles[n];
        let painted = !s.visibility_hidden
            && (matches!(&d.node(n).kind,Kind::Text(t) if t.chars().any(|c|!c.is_whitespace() && !matches!(c,'\u{200b}'|'\u{feff}'|'\u{ad}')))
                || matches!(
                    tag,
                    "img" | "input" | "textarea" | "select" | "button" | "hr"
                )
                || s.menu().is_some()
                || (tag == "a"
                    && d.attribute(n, "href").is_some()
                    && d.attribute(n, "aria-label").is_some()));
        content[n] = painted || d.node(n).children.iter().any(|&c| content[c]);
        if content[n] {
            continue;
        }
        // An otherwise empty wrapper around suppressed descendants is a
        // common source of phantom gaps. Use the box and subtree, never a
        // publisher's naming conventions. Keep explicit spacers and anchors.
        let wrapper = matches!(
            tag,
            "div" | "section" | "aside" | "header" | "footer" | "figure"
        );
        let decorated = s.background.is_some()
            || s.border.is_some()
            || s.border_top_w() + s.border_bottom_w() + s.border_left_w() + s.border_right_w() > 0.;
        let empty_slot = wrapper
            && !decorated
            && d.attribute(n, "id").is_none()
            && matches!(s.height, Dim::Auto)
            && (d.node(n).children.iter().any(|&c| d.is_element(c))
                || matches!(s.min_height,Dim::Px(h) if h>=s.font_size*3.));
        if wrapper
            && !empty_slot
            && (decorated
                || matches!(s.height,Dim::Px(h) if h>0.)
                || d.attribute(n, "id").is_some())
        {
            content[n] = true;
        }
        if s.display == Display::ListItem
            || empty_slot
            || tag == "nav"
            || (matches!(tag, "ul" | "ol") && !d.node(n).children.is_empty())
        {
            styles[n].display = Display::None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_depends_on_content_and_styles_not_publisher_names() {
        for (host, class) in [
            ("news.example", "ad-slot"),
            ("outside.test", "a8B7c"),
            ("docs.example", "column"),
        ] {
            let html = format!(
                r#"<style>.{class}{{min-height:180px;padding:20px}}</style>
              <div class="{class}"><span hidden>hidden</span></div>
              <section class="{class}"><a href="https://{host}/">Visit</a></section>
              <div><div style="height:42px"></div></div>
              <ul><li><form><button>Send</button></form></li></ul>"#
            );
            let (d, s) = page(&html);
            assert_eq!(s[d.find(1, "div").unwrap()].display, Display::None);
            for name in ["section", "li", "button"] {
                assert_ne!(s[d.find(1, name).unwrap()].display, Display::None);
            }
            let layout = crate::web::fixture_layout(&html).0;
            assert_eq!(
                layout.height,
                crate::web::fixture_layout(&html.replace(class, "xyz"))
                    .0
                    .height
            );
            assert!(layout.links.iter().any(|(_, url)| url.contains(host)));
        }
    }
    #[test]
    fn nested_clutter_collapses_without_losing_media_or_spacers() {
        let (doc, styles) = page(
            r#"<ul><li><div><span><i hidden>Skip</i></span></div></li>
        <li><img src="a.png"></li><li>Read</li></ul>
        <div class="ad-slot"><p hidden>Ad</p></div><aside class="ad-slot">Sponsor</aside>
        <section style="height:40px"></section>"#,
        );
        let list = doc.find(1, "ul").unwrap();
        let items: Vec<_> = doc
            .node(list)
            .children
            .iter()
            .filter(|&&n| doc.name(n) == "li")
            .map(|&n| styles[n].display)
            .collect();
        assert_eq!(items, [Display::None, Display::ListItem, Display::ListItem]);
        assert!(
            doc.nodes
                .iter()
                .enumerate()
                .any(|(i, _)| doc.name(i + 1) == "div"
                    && doc.attribute(i + 1, "class") == Some("ad-slot")
                    && styles[i + 1].display == Display::None)
        );
        for name in ["aside", "section"] {
            assert_ne!(styles[doc.find(1, name).unwrap()].display, Display::None);
        }
    }
    #[test]
    fn choose_responsive_photo_at_mobile_density_and_preserve_query_commas() {
        assert_eq!(
            responsive_source(
                "huge.jpg 2560w, a.jpg?resize=430,269 430w, b.jpg?resize=768,502 768w",
                720
            ),
            Some("b.jpg?resize=768,502")
        );
        assert_eq!(
            responsive_source("data:image/svg+xml,bad 720w, big.jpg 3000w", 720),
            None
        );
    }
    fn page(html: &str) -> (Document, Vec<Style>) {
        engine::register_names();
        let mut doc = engine::dom::parse(html);
        prepare(&mut doc);
        let mut styles =
            engine::style::compute(&doc, &engine::style::Sheet::from_document(&doc, &[]));
        adjust(&doc, &mut styles);
        (doc, styles)
    }
    #[test]
    fn phone_layout_hides_drawer_and_preserves_explicit_overrides() {
        let (d, s) = page(
            r#"<style>:root{--menu:310px}nav{position:fixed;left:calc(-1 * var(--menu))}
            div{opacity:0} @media (width < 48rem){div{opacity:1}}
            article{min-width:1024px}p{font-size:72px}
            </style><nav>menu</nav><article><div>body</div>
            <p>body <span>also body</span></p><aside style="content-visibility:hidden">no</aside>
            <section style="visibility:hidden"><b style="visibility:visible">yes</b><img src="hidden.jpg"></section></article>"#,
        );
        let st = |name: &str| &s[d.find(1, name).unwrap()];
        for name in ["nav", "aside", "img"] {
            assert_eq!(st(name).display, Display::None, "{name}");
        }
        assert_ne!(st("div").display, Display::None);
        assert!(!st("b").visibility_hidden);
        assert_eq!(st("article").min_width, Dim::Auto);
        assert_eq!(st("span").font_size, 42.);
    }
    #[test]
    fn inline_vector_becomes_an_inert_local_picture() {
        let (d, _) = page(
            r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" onclick="x()"/></svg>"#,
        );
        let key = d.attribute(d.find(1, "img").unwrap(), "src").unwrap();
        assert!(!key.contains("onclick"));
        assert!(codecs::svg(key.strip_prefix(codecs::INLINE).unwrap(), 48).is_some());
    }
}
