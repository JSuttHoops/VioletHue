//! VioletOS's own article extraction with a compact, local presentation.
//! Never re-request a page to read it. Build a second layout only while
//! reading, and let the tab's normal lifetime govern both representations.
use super::{Layout, W, can_share_ui_fonts, dom, layout, style};
use crate::reading::{Reading, Theme, Typeface};
use engine::{reader, violet::Fonts};
mod content;

const ARTICLE_LIMIT: usize = 96 * 1024;

fn present(article: content::Article) -> Option<Box<str>> {
    let minutes = article.words.div_ceil(220);
    let mut header = format!("<body><div class=\"meta\">READER   ·   {minutes} MIN READ</div>");
    if !article.title.is_empty() {
        header.push_str("<h1 id=\"headline\">");
        escape(&mut header, &article.title)?;
        header.push_str("</h1>");
    }
    if let Some(author) = article.byline {
        header.push_str("<small id=\"byline\">");
        escape(&mut header, &author)?;
        header.push_str("</small>");
    }
    let mut source = article.body;
    if source.len() + header.len() > ARTICLE_LIMIT {
        return None;
    }
    source.insert_str(0, &header);
    Some(source.into_boxed_str())
}

fn stylesheet(settings: Reading) -> String {
    let palette = settings.theme.palette();
    let size = settings.size.px();
    format!(
        r#"<style>
body{{background:#{paper:06x};color:#{ink:06x};margin:0;padding:30px 23px 55px;font-size:{size}px;line-height:{height}}}
.meta{{display:block;font-weight:700;font-size:12px;line-height:1.4;color:#{accent:06x};padding-bottom:12px;border-bottom:1px solid #{muted:06x}}}
h1{{font-size:{title}px;line-height:1.13;margin:16px 0 19px}}
h2{{font-size:{heading}px;line-height:1.24;margin:25px 0 10px}}
p{{margin:0 0 {size}px}}
small{{display:block;color:#{muted:06x};font-size:15px;margin:0 0 16px}}
a{{color:#{accent:06x};text-decoration:underline}}
img{{display:block;margin:12px 0}}
li{{margin:5px 0 5px 18px}}
pre{{font-size:{code}px;white-space:pre-wrap}}
blockquote{{margin:19px 0;padding-left:14px;border-left:2px solid #{accent:06x};color:#{muted:06x}}}
</style>"#,
        paper = palette.paper & 0xffffff,
        ink = palette.text & 0xffffff,
        accent = palette.accent & 0xffffff,
        muted = palette.muted & 0xffffff,
        height = settings.spacing.line_height(),
        title = size + 14,
        heading = size + 6,
        code = size - 2
    )
}

struct Saved {
    page: Layout,
    y: i32,
    face: Typeface,
    settings: Reading,
}

// Reader only paints our four colors. A palette switch can reuse the current
// line breaks, link rectangles and glyphs, even on a very long article.
fn recolor(layout: &mut Layout, from: Theme, to: Theme) {
    let old = from.palette();
    let new = to.palette();
    layout.background = new.paper;
    for item in &mut layout.items {
        let (layout::Item::Text { color, .. }
        | layout::Item::Fill { color, .. }
        | layout::Item::Dot { color, .. }) = item;
        *color = match *color {
            c if c == old.text => new.text,
            c if c == old.paper => new.paper,
            c if c == old.muted => new.muted,
            c if c == old.accent => new.accent,
            c => c,
        };
    }
}

pub(super) struct Reader {
    source: Box<str>,
    saved: Option<Box<Saved>>,
}

impl Reader {
    #[cfg(feature = "full")]
    pub(super) fn into_source(self) -> Box<str> {
        self.source
    }
    pub(super) fn offline(source: Box<str>) -> Self {
        Self {
            source,
            saved: None,
        }
    }
    // Only our own escaped markup reaches here. Keep captions and alt text
    // without retaining remote image URLs, tracking pixels or empty boxes.
    pub(super) fn snapshot(&self) -> Box<str> {
        let mut body = self.source.as_ref();
        let mut out = String::with_capacity(body.len());
        while let Some((before, after)) = body.split_once("<img ") {
            out.push_str(before);
            let Some((image, rest)) = after.split_once('>') else {
                break;
            };
            if let Some((_, alt)) = image.split_once(" alt=\"")
                && let Some(alt) = alt.strip_suffix('"')
            {
                out.push_str(alt);
            }
            body = rest;
        }
        out.push_str(body);
        out.into_boxed_str()
    }
    pub(super) fn extract(doc: &dom::Document, size: usize) -> Option<Self> {
        if size > 512 * 1024 || doc.nodes.len() > 12_000 || doc.truncated {
            return None;
        }
        Some(Self {
            source: present(content::extract(doc)?)?,
            saved: None,
        })
    }
    pub(super) fn page_y(&self) -> Option<i32> {
        self.saved.as_deref().map(|s| s.y)
    }
    pub(super) fn fonts(&self) -> Option<Fonts> {
        self.saved.as_deref().map(|s| s.face.fonts())
    }
    pub(super) fn switch(
        &mut self,
        layout: &mut Layout,
        y: i32,
        to: Option<i32>,
        settings: Reading,
    ) -> i32 {
        if let Some(offset) = to {
            if let Some(saved) = self.saved.as_deref_mut()
                && settings.face == saved.settings.face
                && settings.size == saved.settings.size
                && settings.spacing == saved.settings.spacing
            {
                recolor(layout, saved.settings.theme, settings.theme);
                saved.settings = settings;
                return y;
            }
            let mut html = stylesheet(settings);
            html.push_str(&self.source);
            let doc = dom::parse(&html);
            let face = if settings.face == Typeface::Inter && !can_share_ui_fonts(&doc) {
                Typeface::Go
            } else {
                settings.face
            };
            let styles = style::compute(&doc, &style::Sheet::from_document(&doc, &[]));
            let reading = layout::layout_with_vectors(&doc, &styles, &face.fonts(), W, true);
            if let Some(saved) = self.saved.as_deref_mut() {
                let offset = reflow_offset(layout, &reading, y);
                saved.face = face;
                saved.settings = settings;
                *layout = reading;
                return offset;
            }
            self.saved = Some(Box::new(Saved {
                page: std::mem::replace(layout, reading),
                y,
                face,
                settings,
            }));
            return offset;
        }
        if let Some(previous) = self.saved.take() {
            *layout = previous.page;
            return previous.y;
        }
        y
    }
}

// Keep the same paragraph at the top and the same fraction of the way through
// it as the selected typeface or text size changes the number of lines.
fn reflow_offset(old: &Layout, new: &Layout, y: i32) -> i32 {
    let (mut start, mut end) = ((0, 0), (old.height, new.height));
    for (name, &at) in &old.anchors {
        let Some(&next) = new.anchors.get(name) else {
            continue;
        };
        if at <= y && at > start.0 {
            start = (at, next);
        }
        if at > y && at < end.0 {
            end = (at, next);
        }
    }
    let progress = i64::from(y - start.0) * i64::from(end.1 - start.1);
    start.1 + (progress / i64::from((end.0 - start.0).max(1))) as i32
}

/// Text and destinations from the source DOM must stay data. All markup
/// comes from our allowlist. Only image URLs enter the normal image window.
fn escape(out: &mut String, input: &str) -> Option<()> {
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
        if out.len() > ARTICLE_LIMIT {
            return None;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_lists_and_empty_cards_but_keep_story_header_and_photo() {
        engine::register_names();
        for html in [
            "<main><h1>Menu</h1><p>Explore</p></main>",
            "<article><p><a href='/post'>Full article</a></p></article>",
            "<main><article><p>One</p></article><article><p>Two</p></article><article><p>Three</p></article></main>",
        ] {
            assert!(Reader::extract(&dom::parse(html), html.len()).is_none());
        }
        let html = r#"<figure class="wp-block-post-featured-image"><img width="1000" height="500" src="lead.webp"></figure>
        <article><header><h1>Ocean life</h1><nav><p>Menu</p></nav><p>Short summary.</p></header>
        <ul><li><button>Share</button></li></ul>
        <p>Marine biologists spent the past ten years watching changes on this island. The survey recorded a rapid increase in the number of different birds living along this part of the coast.</p></article>"#;
        let article = Reader::extract(&dom::parse(html), html.len()).unwrap();
        assert_eq!(article.source.matches("lead.webp").count(), 1);
        assert!(article.source.contains("Short summary."));
        assert!(!article.source.contains("Menu") && !article.source.contains("<li"));
    }

    #[test]
    fn article_metadata_is_separate_from_body_text_and_never_becomes_markup() {
        engine::register_names();
        let html = r#"<meta name="author" content="Jane &amp; Jo">
            <article><h1>Sea &lt;img src=bad&gt;</h1><p>Low tide.</p></article>"#;
        let article = content::extract(&dom::parse(html)).unwrap();
        assert_eq!(article.title, "Sea <img src=bad>");
        assert_eq!(article.byline.as_deref(), Some("Jane & Jo"));
        assert_eq!(article.words, 2);
        assert!(!article.body.contains("Sea"));
        let page = dom::parse(&present(article).unwrap());
        assert!(page.find(1, "img").is_none());
        assert!(page.text(1).contains("Jane & Jo"));
        assert!(page.text(1).contains("Sea <img src=bad>"));
    }

    #[test]
    fn inline_links_figures_and_captions_survive_without_page_code() {
        engine::register_names();
        let html = r#"<article><h1>Ocean</h1><nav><a href="/menu">Skip me</a></nav>
            <p>See the <a href="../waves?x=1&amp;y=2" onclick="bad()"><b>wind</b> and waves</a> in this report.
            <a href="javascript:bad()">Plain text</a><img src="/px.gif" width="1" height="1"></p>
            <figure><a href="/full"><img width="1200" height="800" src="/beach.jpg" alt="Sun &amp; sea" onload="bad()"></a>
            <figcaption>On the sand</figcaption></figure>
            <p hidden>Invisible</p><p>Look <img src="data:image/gif,abc" data-src="/sky.png" width="160" height="100"> outside.</p>
            <script>bad()</script></article>"#;
        let mut reader = Reader::extract(&dom::parse(html), html.len()).unwrap();
        for absent in ["Skip me", "bad()", "/px.gif", "Invisible", "data:image"] {
            assert!(!reader.source.contains(absent));
        }
        assert!(reader.source.contains("Plain text") && reader.source.contains("On the sand"));
        let mut page = Layout::default();
        reader.switch(&mut page, 0, Some(0), Reading::default());
        assert!(page.links.iter().any(|(_, s)| s == "../waves?x=1&y=2"));
        assert!(page.links.iter().any(|(_, s)| s == "/full"));
        assert_eq!(page.images.len(), 2);
        assert_eq!(page.images[0].alt, "Sun & sea");
        assert_eq!(page.images[1].src, "/sky.png");
        assert!(page.images.iter().all(|i| i.rect.x1 <= W));
    }
    #[test]
    fn reflow_preserves_the_visible_paragraph_and_font_settings_change_metrics() {
        use crate::reading::{Size, Spacing};
        engine::register_names();
        let html = include_str!("../../../pages/coast.html");
        let doc = dom::parse(html);
        let mut reader = Reader::extract(&doc, html.len()).unwrap();
        let mut layout = Layout::default();
        let mut settings = Reading::default();
        reader.switch(&mut layout, 215, Some(0), settings);
        let height = layout.height;
        let y = layout.anchors["b3"];
        settings.spacing = Spacing::Airy;
        let y = reader.switch(&mut layout, y, Some(y), settings);
        assert!(layout.height > height);
        assert_eq!(y, layout.anchors["b3"]);
        let height = layout.height;
        settings.size = Size::Largest;
        let y = reader.switch(&mut layout, y, Some(y), settings);
        assert!(layout.height > height);
        assert_eq!(y, layout.anchors["b3"]);
        for (theme, _) in Theme::ALL {
            settings.theme = theme;
            assert_eq!(reader.switch(&mut layout, y, Some(y), settings), y);
            assert_eq!(layout.background, theme.palette().paper);
        }
        assert_eq!(reader.switch(&mut layout, y, None, settings), 215);
    }
    #[test]
    fn reader_escapes_text_and_never_retains_unbounded_copies() {
        engine::register_names();
        let html = r#"<title>Far &amp; near</title><article><nav>Do not keep</nav>
            <p>A &lt;link href=bad&gt; and an &lt;img src=bad&gt; are plain text.</p>
            <p>Further down the coast we found another small trail.</p>
            <h2>Further reading</h2><a href="/coast&quot; id=&quot;other">Next page</a></article>"#;
        let doc = dom::parse(html);
        let reader = Reader::extract(&doc, html.len()).unwrap();
        let clean = dom::parse(&reader.source);
        assert!(clean.find(1, "img").is_none());
        assert!(clean.find(1, "link").is_none());
        assert!(!clean.text(1).contains("Do not keep"));
        assert!(clean.text(1).contains("<img src=bad>"));
        let link = clean.find(1, "a").unwrap();
        assert_ne!(clean.attribute(link, "id"), Some("other"));
        assert_eq!(clean.attribute(link, "href"), Some("/coast\" id=\"other"));
        assert!(Reader::extract(&doc, 512 * 1024 + 1).is_none());
        let long = format!("<article><p>{}</p></article>", "a".repeat(ARTICLE_LIMIT));
        assert!(Reader::extract(&dom::parse(&long), long.len()).is_none());
    }
}
