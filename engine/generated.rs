// Generated content is added after the author cascade. Generated nodes
// never participate in selector matching, Reader extraction or navigation.
use crate::dom::{self, Kind as NodeKind};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Inset {
    Pixels(f32),
    Percent(f32),
}
impl Inset {
    fn parse(value: &str, em: f32) -> Option<Self> {
        if let Some(p) = value.strip_suffix('%') {
            return p
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite())
                .map(Self::Percent);
        }
        length(value, em, 0.).map(Self::Pixels)
    }
    pub(crate) fn resolve(self, basis: i32) -> i32 {
        let px = match self {
            Self::Pixels(x) => x,
            Self::Percent(n) => n * basis as f32 / 100.,
        };
        px.clamp(-1600., 1600.).round() as i32
    }
}

// CSS media queries use the initial font, declarations use the document
// root. Resolve after var() substitution, before parsing the shorthand.
fn root_units(v: &str, root: f32) -> Cow<'_, str> {
    if root == BASE || !v.contains("rem") || v.contains("url(") {
        return Cow::Borrowed(v);
    }
    let mut from = 0;
    let mut result = String::new();
    // A quoted font-family may follow the length in a font shorthand.
    let sizes = v.split(['"', '\'']).next().unwrap_or(v);
    for (end, _) in sizes.match_indices("rem") {
        let mut start = end;
        while start > from && matches!(v.as_bytes()[start - 1], b'0'..=b'9' | b'.') {
            start -= 1;
        }
        if start == end
            || v.as_bytes()
                .get(end + 3)
                .is_some_and(u8::is_ascii_alphabetic)
        {
            continue;
        }
        if let Ok(n) = v[start..end].parse::<f32>() {
            use std::fmt::Write;
            result.push_str(&v[from..start]);
            let _ = write!(result, "{}px", n * root / SCALE);
            from = end + 3;
        }
    }
    if from == 0 {
        return Cow::Borrowed(v);
    }
    result.push_str(&v[from..]);
    Cow::Owned(result)
}

fn take_pseudo<'a>(matched: &mut Vec<&'a Rule>) -> Vec<&'a Rule> {
    let mut out = Vec::new();
    matched.retain(|&r| {
        if r.pseudo.is_some() {
            out.push(r);
            false
        } else {
            true
        }
    });
    out
}

fn content_text(v: &str, d: &Document, node: usize) -> Option<String> {
    if let Some(name) = v.strip_prefix("attr(").and_then(|v| v.strip_suffix(')')) {
        return d
            .attribute(node, name.trim())
            .filter(|s| s.len() <= 256)
            .map(str::to_owned);
    }
    if v.len() < 2
        || v.len() > 256
        || !v.starts_with(['\'', '"'])
        || v.as_bytes().first() != v.as_bytes().last()
    {
        return None;
    }
    let mut it = v[1..v.len() - 1].chars().peekable();
    let mut result = String::new();
    while let Some(mut c) = it.next() {
        if c == '\\' {
            c = it.next()?;
            if let Some(mut hex) = c.to_digit(16) {
                for _ in 1..6 {
                    let Some(x) = it.peek().and_then(|x| x.to_digit(16)) else {
                        break;
                    };
                    hex = hex * 16 + x;
                    it.next();
                }
                if it.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                    it.next();
                }
                c = char::from_u32(hex)?;
            }
        }
        // Private-use icon fonts would produce unrelated or missing glyphs.
        if c.is_control() || matches!(c,'\u{e000}'..='\u{f8ff}'|'\u{f0000}'..='\u{10ffff}') {
            return None;
        }
        result.push(c);
    }
    Some(result)
}

fn css_url(value: &str) -> Option<&str> {
    let raw = value.trim().strip_prefix("url(")?.trim_start();
    let (url, tail) = if raw.starts_with(['\'', '"']) {
        let quote = raw.chars().next()?;
        let mut escaped = false;
        let pos = raw[1..].char_indices().find_map(|(index, c)| {
            if escaped {
                escaped = false;
                None
            } else if c == '\\' {
                escaped = true;
                None
            } else {
                (c == quote).then_some(index + 1)
            }
        })?;
        let (s, t) = (&raw[1..pos], &raw[pos + 1..]);
        (s, t.trim_start().strip_prefix(')')?)
    } else {
        raw.split_once(')')?
    };
    let url = url.trim();
    if url.is_empty()
        || url.len() > 4096
        || url.chars().any(char::is_control)
        || tail.contains("url(")
    {
        None
    } else {
        Some(url)
    }
}

impl Style {
    pub(crate) fn mask_color(&self) -> Option<u32> {
        self.extra.as_ref()?.mask.as_ref().map(|_| self.color)
    }
}

struct Generated {
    parent: usize,
    before: bool,
    style: Style,
    text: String,
}
fn generate(
    d: &Document,
    node: usize,
    host: &Style,
    rules: &[&Rule],
    sheet: &Sheet,
    root: f32,
    out: &mut Vec<Generated>,
) {
    if out.len() >= 256
        || host.visibility_hidden
        || matches!(
            d.name(node),
            "img" | "input" | "button" | "textarea" | "select"
        )
    {
        return;
    }
    for side in 0..2 {
        let selected = || {
            rules
                .iter()
                .filter(|r| r.pseudo == Some(side))
                .flat_map(|r| &sheet.decl_blocks[r.decl_block])
        };
        let Some(decl) = selected()
            .filter(|d| d.property == "content")
            .max_by_key(|d| d.important)
        else {
            continue;
        };
        let value = resolve_vars(&decl.value, host.vars.as_deref(), 0);
        let Some(text) = content_text(value.trim(), d, node) else {
            continue;
        };
        let mut style = host.inherit();
        for important in [false, true] {
            for a in selected()
                .filter(|d| d.important == important && !d.is_custom && d.property != "content")
            {
                apply(
                    &mut style,
                    &a.property,
                    &a.value,
                    a.has_var,
                    host.font_size,
                    sheet.dark,
                    root,
                );
            }
        }
        style.vars = None;
        if style.display == Display::None
            || style.visibility_hidden
            || style.opacity <= 0.
            || style.visually_hidden
        {
            continue;
        }
        let masked = style.mask_color().is_some();
        if text.is_empty()
            && !masked
            && style.background.is_none()
            && style.border.is_none()
            && style.border_bottom.is_none()
        {
            continue;
        }
        if style.out_of_flow {
            style.display = Display::Block;
        } else if masked || style.margin_left > 0. || style.margin_right > 0. {
            style.display = Display::InlineBlock;
        }
        if out.len() < 256 {
            out.push(Generated {
                parent: node,
                before: side == 0,
                style,
                text,
            });
        }
    }
}

/// Resolve masks on empty icon boxes only. A failed icon cannot cover its
/// adjacent label. Only same-origin HTTPS or inline SVG is eligible.
fn icon(
    d: &mut Document,
    node: usize,
    s: &mut Style,
    base: Option<&crate::url::Url>,
    budget: &mut usize,
) {
    let Some(raw) = s.extra.as_ref().and_then(|x| x.mask.as_deref()) else {
        return;
    };
    if !d.node(node).children.is_empty() || !matches!(d.name(node), "span" | "i" | "b" | "div") {
        return;
    }
    let source = if let Some(xml) = raw
        .strip_prefix("data:image/svg+xml;utf8,")
        .or_else(|| raw.strip_prefix("data:image/svg+xml;charset=utf-8,"))
    {
        Some(format!(
            "data:image/svg+xml;utf8,{}",
            xml.replace("\\\"", "\"").replace("\\'", "'")
        ))
    } else if raw.starts_with("data:image/svg+xml,")
        || raw.starts_with("data:image/svg+xml;base64,")
    {
        Some(raw.to_string())
    } else {
        base.filter(|b| b.https).and_then(|b| {
            if !raw.starts_with('/') && !raw.starts_with("https://") {
                return None;
            }
            let url = b.join(raw)?;
            (url.same_origin(b) && !url.is_private_or_local_host()).then(|| url.document())
        })
    };
    let Some(src) = source.filter(|v| v.len() <= 4096 && v.len() <= *budget) else {
        s.display = Display::None;
        return;
    };
    *budget -= src.len();
    s.color = s.background.take().unwrap_or(s.color);
    if let NodeKind::Element {
        name, attributes, ..
    } = &mut d.nodes[node - 1].kind
    {
        *name = "img".into();
        attributes.retain(|(k, _)| k != "src");
        attributes.push(("src".into(), src));
    }
    if matches!(s.width, Dim::Auto) {
        s.width = Dim::Px(s.font_size.clamp(12., 96.));
    }
    if matches!(s.height, Dim::Auto) {
        s.height = s.width;
    }
}

pub fn mobile_styles(
    d: &mut Document,
    sheet: &Sheet,
    base: Option<&crate::url::Url>,
) -> Vec<Style> {
    let mut pending = Vec::new();
    let mut styles = compute_styles(d, sheet, Some(&mut pending));
    // Reserve exactly the additional slots instead of doubling a long
    // document's Style vector for a handful of decorations.
    let count = (pending.len() * 2).min(dom::MAX_DOM_NODES.saturating_sub(d.nodes.len()));
    styles.reserve_exact(count);
    d.nodes.reserve_exact(count);
    for mut g in pending {
        if d.nodes.len() + 2 > dom::MAX_DOM_NODES {
            break;
        }
        let id = d.decorate(
            g.parent,
            NodeKind::Element {
                html: true,
                name: "span".into(),
                attributes: vec![],
            },
            g.before,
        );
        debug_assert_eq!(id, styles.len());
        g.style.font_size = g.style.font_size.clamp(12., 96.);
        styles.push(g.style);
        if !g.text.is_empty() {
            d.decorate(id, NodeKind::Text(g.text), false);
            styles.push(styles[id].inherit());
        }
    }
    let mut budget = 64 * 1024;
    for (n, s) in styles.iter_mut().enumerate().skip(1) {
        // The layout pass reads computed fields only.
        s.vars = None;
        if let NodeKind::Text(t) = &mut d.nodes[n - 1].kind {
            s.casing.transform(t);
        } else if s.display != Display::None {
            icon(d, n, s, base, &mut budget);
        }
    }
    styles
}
