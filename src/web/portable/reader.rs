//! VioletOS's own article extraction with a compact, local presentation.
//! Never re-request a page to read it. Build a second layout only while
//! reading, and let the tab's normal lifetime govern both representations.
use super::{Layout, W, dom, layout, style};
use engine::{
    reader::{self, Block},
    violet::Fonts,
};

const ARTICLE_LIMIT: usize = 96 * 1024;
const STYLE: &str = r#"<style>
body{background:#f8f6ef;color:#211e25;margin:0;padding:24px 22px 48px;font-size:19px;line-height:1.6}
h1{font-size:32px;line-height:1.18;margin:14px 0 22px}
h2{font-size:23px;line-height:1.3;margin:24px 0 9px}
p{margin:0 0 18px}
small,blockquote{color:#605379}a{color:#5931c8}
blockquote{padding-left:14px;border-left:2px solid #7451c2}
</style><body><small>VIOLETHUE   /   READER</small>"#;

pub(super) struct Reader {
    source: Box<str>,
    saved: Option<Box<(Layout, i32)>>,
}

impl Reader {
    pub(super) fn extract(doc: &dom::Document, size: usize) -> Option<Self> {
        if size > 512 * 1024 || doc.nodes.len() > 12_000 || doc.truncated {
            return None;
        }
        let article = reader::extract(doc)?;
        if !article
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Paragraph(_) | Block::Code(_) | Block::Quote(_)))
        {
            return None;
        }
        let mut source = String::from(STYLE);
        let mut element = |tag: &str, text: &str, href: Option<&str>| -> Option<()> {
            if text.is_empty() {
                return Some(());
            }
            source.push('<');
            source.push_str(tag);
            if let Some(url) = href {
                source.push_str(" href=\"");
                escape(&mut source, url)?;
                source.push('"');
            }
            source.push('>');
            escape(&mut source, text)?;
            source.push_str("</");
            source.push_str(tag);
            source.push('>');
            (source.len() <= ARTICLE_LIMIT).then_some(())
        };
        element("h1", &article.title, None)?;
        if let Some(byline) = article.byline {
            element("small", &byline, None)?;
        }
        for block in article.blocks {
            match block {
                Block::Heading(_, text) => element("h2", &text, None)?,
                Block::Paragraph(text) => element("p", &text, None)?,
                Block::Quote(text) => element("blockquote", &text, None)?,
                Block::Code(text) => element("pre", &text, None)?,
                Block::ListItem(text) => element("li", &text, None)?,
                Block::Image { alt, .. } => element("small", &alt, None)?,
                Block::Link { text, href } => element("a", &text, Some(&href))?,
            }
        }
        Some(Self {
            source: source.into_boxed_str(),
            saved: None,
        })
    }
    pub(super) fn page_y(&self) -> Option<i32> {
        self.saved.as_deref().map(|(_, y)| *y)
    }
    pub(super) fn switch(
        &mut self,
        layout: &mut Layout,
        fonts: &Fonts,
        y: i32,
        to: Option<i32>,
    ) -> i32 {
        if let Some(offset) = to {
            if self.saved.is_none() {
                let doc = dom::parse(&self.source);
                let styles = style::compute(&doc, &style::Sheet::from_document(&doc, &[]));
                let reading = layout::layout(&doc, &styles, fonts, W);
                self.saved = Some(Box::new((std::mem::replace(layout, reading), y)));
            }
            return offset;
        }
        if let Some(previous) = self.saved.take() {
            let (page, offset) = *previous;
            *layout = page;
            return offset;
        }
        y
    }
}

/// Text and link destinations from the source DOM must stay data. This
/// synthetic document is never passed to a stylesheet or image fetcher.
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
        assert_eq!(clean.attribute(link, "id"), None);
        assert_eq!(clean.attribute(link, "href"), Some("/coast\" id=\"other"));
        assert!(Reader::extract(&doc, 512 * 1024 + 1).is_none());
        let long = format!("<article><p>{}</p></article>", "a".repeat(ARTICLE_LIMIT));
        assert!(Reader::extract(&dom::parse(&long), long.len()).is_none());
    }
}
