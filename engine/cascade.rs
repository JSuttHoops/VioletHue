// Included within style. Sparse data avoids paying for grid templates,
// generated text and positioning on every text node.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Placement {
    #[default]
    Flow,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Extra {
    pub mask: Option<std::sync::Arc<str>>,
    pub menu: Option<u8>,
    pub align_self: Option<AlignItems>,
    pub justify_self: Option<AlignItems>,
    pub justify_items: Option<AlignItems>,
    pub position: Placement,
    pub offsets: [Option<Inset>; 4],
    pub grid: bool,
    pub columns: Vec<taffy::prelude::TrackSizingFunction>,
    pub auto_columns: Option<(f32, bool)>,
    pub rows: Vec<taffy::prelude::TrackSizingFunction>,
    pub span: u16,
    pub row_span: u16,
    pub order: i16,
    pub ratio: Option<f32>,
    pub cover: bool,
    pub explicit_gap: bool,
}
impl Style {
    fn extension(&mut self) -> &mut Extra {
        self.extra.get_or_insert_with(Default::default)
    }
    pub fn menu(&self) -> Option<u8> {
        self.extra.as_ref().and_then(|x| x.menu)
    }
    pub fn mark_menu(&mut self, index: u8) {
        self.extension().menu = Some(index);
        self.display = Display::InlineBlock;
        self.width = Dim::Px(76.);
        self.height = Dim::Px(76.);
        self.min_width = Dim::Px(76.);
        self.max_width = Dim::Auto;
        self.min_height = Dim::Auto;
        self.margin_left = 0.;
        self.margin_right = 0.;
        self.margin_top = 0.;
        self.margin_bottom = 0.;
        self.padding_left = 0.;
        self.padding_right = 0.;
        self.padding_top = 0.;
        self.padding_bottom = 0.;
        self.background = None;
        self.set_all_borders(None);
        self.extension().offsets = [None; 4];
        self.extension().position = Placement::Flow;
        self.out_of_flow = false;
        self.visibility_hidden = false;
    }
}

fn components(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut level = 0usize;
    let mut from = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => level += 1,
            ')' => level = level.saturating_sub(1),
            c if c.is_whitespace() && level == 0 => {
                if from < i {
                    parts.push(&s[from..i]);
                }
                from = i + c.len_utf8();
                if parts.len() >= 24 {
                    return parts;
                }
            }
            _ => (),
        }
    }
    if from < s.len() {
        parts.push(&s[from..]);
    }
    parts
}

fn css_identifier(chars: &[char], i: &mut usize) -> String {
    let mut value = String::new();
    while let Some(&ch) = chars.get(*i) {
        if ch == '\\' && *i + 1 < chars.len() {
            *i += 1;
            let start = *i;
            while *i - start < 6 && chars.get(*i).is_some_and(|c| c.is_ascii_hexdigit()) {
                *i += 1;
            }
            if *i > start {
                let hex = chars[start..*i].iter().collect::<String>();
                value.push(
                    u32::from_str_radix(&hex, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .unwrap_or(char::REPLACEMENT_CHARACTER),
                );
                if chars.get(*i).is_some_and(|c| c.is_whitespace()) {
                    *i += 1;
                }
                continue;
            }
        } else if !(ch.is_alphanumeric() || ch == '-' || ch == '_' || !ch.is_ascii()) {
            break;
        }
        value.push(chars[*i]);
        *i += 1;
    }
    value
}

// The native layout engine currently uses horizontal, left-to-right boxes.
// Map longhands at declaration time so physical/logical overrides, variable
// substitution, !important and existing value limits follow one cascade.
fn physical_property(property: &str) -> &str {
    match property {
        "inline-size" => "width",
        "block-size" => "height",
        "min-inline-size" => "min-width",
        "min-block-size" => "min-height",
        "max-inline-size" => "max-width",
        "max-block-size" => "max-height",
        "inset-inline-start" => "left",
        "inset-inline-end" => "right",
        "inset-block-start" => "top",
        "inset-block-end" => "bottom",
        "border-block-start" => "border-top",
        "border-block-end" => "border-bottom",
        "border-inline-start" => "border-left",
        "border-inline-end" => "border-right",
        "margin-inline-start" => "margin-left",
        "margin-inline-end" => "margin-right",
        "margin-block-start" => "margin-top",
        "margin-block-end" => "margin-bottom",
        "padding-inline-start" => "padding-left",
        "padding-inline-end" => "padding-right",
        "padding-block-start" => "padding-top",
        "padding-block-end" => "padding-bottom",
        "grid-gap" => "gap",
        "grid-row-gap" => "row-gap",
        "grid-column-gap" => "column-gap",
        _ => property,
    }
}

fn alignment(value: &str) -> Option<AlignItems> {
    Some(match value {
        "start" | "flex-start" | "self-start" => AlignItems::Start,
        "end" | "flex-end" | "self-end" => AlignItems::End,
        "center" => AlignItems::Center,
        "stretch" | "normal" => AlignItems::Stretch,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy)]
enum Casing {
    Normal,
    Upper,
    Lower,
    Capitalize,
}
impl Casing {
    fn transform(self, t: &mut String) {
        match self {
            Self::Normal => (),
            Self::Upper if t.is_ascii() => t.make_ascii_uppercase(),
            Self::Lower if t.is_ascii() => t.make_ascii_lowercase(),
            Self::Upper => *t = t.to_uppercase(),
            Self::Lower => *t = t.to_lowercase(),
            Self::Capitalize => {
                let mut start = true;
                let mut out = String::with_capacity(t.len());
                for c in t.chars() {
                    if start && c.is_alphabetic() {
                        out.extend(c.to_uppercase());
                        start = false;
                    } else {
                        out.push(c);
                        if c.is_whitespace() || c == '-' {
                            start = true;
                        } else if c.is_numeric() {
                            start = false;
                        }
                    }
                }
                *t = out;
            }
        }
    }
}

fn mobile_declaration(s: &mut Style, k: &str, v: &str, em: f32) -> bool {
    let inset = |v: &str| Inset::parse(v, em);
    let size = |a: &str| length(a, em, VIEWPORT_CSS_WIDTH * SCALE).map(|x| x.clamp(-1600., 1600.));
    match k {
        "text-transform" => {
            s.casing = match v {
                "uppercase" => Casing::Upper,
                "lowercase" => Casing::Lower,
                "capitalize" => Casing::Capitalize,
                "none" | "initial" => Casing::Normal,
                _ => s.casing,
            };
            return true;
        }
        "text-wrap" | "text-wrap-mode" if matches!(v, "wrap" | "nowrap") => {
            s.nowrap = v == "nowrap";
            return true;
        }
        "place-self" | "place-items" => {
            let mut parts = v.split_whitespace();
            if let Some(a) = parts.next().and_then(alignment)
                && let Some(b) = parts.next().map_or(Some(a), alignment)
                && parts.next().is_none()
            {
                if k == "place-items" {
                    s.align_items = a;
                    s.extension().justify_items = Some(b);
                } else {
                    s.extension().align_self = Some(a);
                    s.extension().justify_self = Some(b);
                }
            }
            return true;
        }
        "align-self" | "justify-self" | "justify-items" => {
            let a = alignment(v);
            if a.is_some() || v == "auto" {
                match k {
                    "align-self" => s.extension().align_self = a,
                    "justify-self" => s.extension().justify_self = a,
                    _ => s.extension().justify_items = a,
                }
            }
            return true;
        }
        "inset-block" | "inset-inline" => {
            let a = components(v);
            if (1..=2).contains(&a.len()) && a.iter().all(|&v| v == "auto" || inset(v).is_some()) {
                let (start, end) = if k == "inset-inline" { (3, 1) } else { (0, 2) };
                s.extension().offsets[start] = inset(a[0]);
                s.extension().offsets[end] = inset(a[a.len() - 1]);
            }
            return true;
        }
        "mask-image" | "-webkit-mask-image" | "mask" | "-webkit-mask" => {
            if let Some(url) = css_url(v) {
                s.extension().mask = Some(std::sync::Arc::from(url));
            } else if v == "none" && s.extra.is_some() {
                s.extension().mask = None;
            }
            return true;
        }
        "border-color" if v.eq_ignore_ascii_case("transparent") => {
            s.set_all_borders(None);
            s.border_color_hint = None;
            return true;
        }
        "gap" | "column-gap" => s.extension().explicit_gap = true,
        "aspect-ratio" => {
            let v = v.strip_prefix("auto ").unwrap_or(v);
            let (a, b) = v.split_once('/').unwrap_or((v, "1"));
            s.extension().ratio = a
                .trim()
                .parse::<f32>()
                .ok()
                .zip(b.trim().parse::<f32>().ok())
                .map(|(w, h)| w / h)
                .filter(|n| (0.02..=50.).contains(n));
        }
        "object-fit" => s.extension().cover = v == "cover",
        "display" => {
            let grid = matches!(v, "grid" | "inline-grid");
            if grid || s.extra.is_some() {
                s.extension().grid = grid;
            }
            if grid {
                s.display = Display::Block;
                return true;
            }
        }
        "grid-template-columns" | "grid-template-rows" => {
            if let Some(tracks) = crate::tracks::parse(v, em) {
                if k.ends_with("columns") {
                    s.extension().auto_columns = crate::tracks::auto_columns(v, em);
                    s.extension().columns = tracks;
                } else {
                    s.extension().rows = tracks;
                }
            }
        }
        "grid-column" | "grid-row" => {
            let span = v
                .split('/')
                .find_map(|p| p.trim().strip_prefix("span ")?.trim().parse::<u16>().ok())
                .unwrap_or(if v.replace(' ', "") == "1/-1" {
                    u16::MAX
                } else {
                    1
                });
            if k.ends_with("column") {
                s.extension().span = span;
            } else {
                s.extension().row_span = span.min(16);
            }
        }
        "order" => {
            if let Ok(n) = v.parse() {
                s.extension().order = n;
            }
        }
        "position" => {
            s.extension().position = match v {
                "relative" => Placement::Relative,
                "absolute" => Placement::Absolute,
                "fixed" => Placement::Fixed,
                "sticky" | "-webkit-sticky" => Placement::Sticky,
                _ => Placement::Flow,
            };
        }
        "top" | "right" | "bottom" | "left" => {
            let i = match k {
                "top" => 0,
                "right" => 1,
                "bottom" => 2,
                _ => 3,
            };
            s.extension().offsets[i] = inset(v);
        }
        "inset" => {
            let a = components(v);
            if let Some(&first) = a.first() {
                let second = a.get(1).copied().unwrap_or(first);
                s.extension().offsets = [
                    inset(first),
                    inset(second),
                    inset(a.get(2).copied().unwrap_or(first)),
                    inset(a.get(3).copied().unwrap_or(second)),
                ];
            }
        }
        "padding-inline" | "padding-block" | "margin-inline" | "margin-block" => {
            let a = components(v);
            if let Some(&first) = a.first() {
                let val = |t| {
                    size(t)
                        .unwrap_or(0.)
                        .clamp(if k.starts_with("margin") { -160. } else { 0. }, 320.)
                };
                let pair = (val(first), val(a.get(1).copied().unwrap_or(first)));
                match k {
                    "padding-inline" => (s.padding_left, s.padding_right) = pair,
                    "padding-block" => (s.padding_top, s.padding_bottom) = pair,
                    "margin-inline" => {
                        (s.margin_left, s.margin_right) = pair;
                        s.margin_left_auto = first == "auto";
                        s.margin_right_auto = a.get(1).copied().unwrap_or(first) == "auto";
                    }
                    _ => (s.margin_top, s.margin_bottom) = pair,
                }
            }
            return true;
        }
        _ => (),
    }
    false
}

// Expand into one bounded buffer. Resolve forward references and nested
// fallbacks without growing an exponential chain of replacement strings.
fn resolve_vars<'a>(
    input: &'a str,
    vars: Option<&HashMap<String, String>>,
    _depth: u8,
) -> Cow<'a, str> {
    fn expand(
        mut text: &str,
        vars: Option<&HashMap<String, String>>,
        out: &mut String,
        path: &mut Vec<String>,
        fuel: &mut usize,
    ) -> Option<()> {
        if path.len() > MAX_VAR_DEPTH as usize {
            return None;
        }
        while let Some(at) = text.find("var(") {
            *fuel = fuel.checked_sub(1)?;
            if out.len() + at > 8192 {
                return None;
            }
            out.push_str(&text[..at]);
            let body = &text[at + 4..];
            let mut n = 1;
            let close = body.find(|c| {
                match c {
                    '(' => n += 1,
                    ')' => n -= 1,
                    _ => (),
                }
                n == 0
            })?;
            let token = &body[..close];
            let (key, fallback) = split_first_top_level(token, ',')
                .map_or((token.trim(), None), |(k, v)| (k.trim(), Some(v.trim())));
            let before = out.len();
            let mut ok = false;
            if !path.iter().any(|v| v == key)
                && let Some(raw) = vars.and_then(|m| m.get(key))
            {
                path.push(key.to_string());
                ok = expand(raw, vars, out, path, fuel).is_some();
                path.pop();
            }
            if !ok {
                out.truncate(before);
                path.push(String::new());
                expand(fallback?, vars, out, path, fuel)?;
                path.pop();
            }
            text = &body[close + 1..];
        }
        if text.len() + out.len() > 8192 {
            return None;
        }
        out.push_str(text);
        Some(())
    }
    if !input.contains("var(") {
        return Cow::Borrowed(input);
    }
    let mut result = String::new();
    if expand(input, vars, &mut result, &mut Vec::new(), &mut 64).is_none() {
        return Cow::Borrowed("");
    }
    Cow::Owned(result)
}

fn weight(c: &Compound) -> u32 {
    let mut total = (c.id.is_some() as u32) * 10000
        + ((c.classes.len() + c.attrs.len()) as u32) * 100
        + c.tag.is_some() as u32;
    for p in &c.pseudos {
        total += match p {
            Pseudo::Any(_, true) => 0,
            Pseudo::Any(options, false) => options.iter().map(weight).max().unwrap_or(0),
            Pseudo::Not(inner) => weight(inner),
            _ => 100,
        };
    }
    total
}
fn pseudo_selector(selector: &str) -> (&str, Option<usize>) {
    let v = selector.trim();
    for (i, end) in ["::before", "::after", ":before", ":after"]
        .iter()
        .enumerate()
    {
        if let Some(base) = v.strip_suffix(end) {
            return (if base.is_empty() { "*" } else { base }, Some(i % 2));
        }
    }
    (v, None)
}

// A fixed 4 KiB index for the whole page. False positives cost a rule
// slot. Only required selector components participate in rejection.
struct Presence([u64; 512]);
impl Presence {
    fn bits(kind: u8, name: &str) -> (usize, u64) {
        let h = name.bytes().fold(2166136261u32 ^ u32::from(kind), |a, c| {
            (a ^ u32::from(c)).wrapping_mul(16777619)
        });
        (
            (h as usize) & 511,
            (1u64 << ((h >> 9) & 63)) | (1u64 << ((h >> 15) & 63)),
        )
    }
    fn add(&mut self, kind: u8, name: &str) {
        let (i, bits) = Self::bits(kind, name);
        self.0[i] |= bits;
    }
    fn has(&self, kind: u8, name: &str) -> bool {
        let (i, bits) = Self::bits(kind, name);
        self.0[i] & bits == bits
    }
    fn possible(&self, sel: &Selector) -> bool {
        sel.parts.iter().all(|c| {
            c.tag.as_ref().is_none_or(|t| t == "*" || self.has(0, t))
                && c.id.as_ref().is_none_or(|t| self.has(1, t))
                && c.classes.iter().all(|t| self.has(2, t))
        })
    }
}

pub struct Stream {
    presence: Presence,
    rules: Vec<Rule>,
    blocks: Vec<Vec<Decl>>,
    remaining: usize,
}
impl Stream {
    pub fn new(d: &Document) -> Self {
        let mut presence = Presence([0; 512]);
        for n in 1..=d.nodes.len() {
            if !d.is_element(n) {
                continue;
            }
            presence.add(0, d.name(n));
            if let Some(id) = d.attribute(n, "id") {
                presence.add(1, id);
            }
            if let Some(cls) = d.attribute(n, "class") {
                for k in cls.split_whitespace() {
                    presence.add(2, k);
                }
            }
        }
        Self {
            presence,
            rules: Vec::new(),
            blocks: Vec::new(),
            remaining: MAX_CSS_BYTES,
        }
    }
    pub fn full(&self) -> bool {
        self.remaining == 0 || self.rules.len() >= MAX_RULES
    }
    pub fn push(&mut self, css: &str) {
        if self.full() {
            return;
        }
        let len = css.len().min(self.remaining);
        self.remaining -= len;
        let clean = strip_comments(&css[..css.floor_char_boundary(len)]);
        parse_sheet_inner(
            &clean,
            &mut self.rules,
            &mut self.blocks,
            false,
            0,
            Some(&self.presence),
        );
    }
    pub fn finish(self) -> Sheet {
        Sheet::indexed(self.rules, self.blocks, false)
    }
}

pub(crate) fn track_length(token: &str, em: f32) -> Option<f32> {
    length(token, em, VIEWPORT_CSS_WIDTH * SCALE)
}
pub(crate) fn track_tokens(text: &str) -> Vec<&str> {
    components(text)
}
