//! Rebuild only known article elements. Never copy site markup, styles,
//! script attributes, or URLs from unrelated text elsewhere on the page.
use super::{ARTICLE_LIMIT, dom, escape, reader};
use crate::address::LIMIT;
use std::fmt::Write;

fn web_reference(raw: &str) -> Option<&str> {
    let s = raw.trim();
    if s.is_empty() || s.len() > LIMIT || s.contains('\\') || s.chars().any(char::is_control) {
        return None;
    }
    // Resolve relative links against the actual page only at navigation
    // time, like normal links. Reject explicit non-web schemes here too.
    if s.split(['/', '?', '#']).next()?.contains(':') {
        let u = url::Url::parse(s).ok()?;
        if !matches!(u.scheme(), "http" | "https")
            || !u.username().is_empty()
            || u.password().is_some()
        {
            return None;
        }
    }
    Some(s)
}

fn image(out: &mut String, d: &dom::Document, n: usize) -> Option<()> {
    let dimension = |attr| {
        d.attribute(n, attr)?
            .trim()
            .trim_end_matches("px")
            .parse::<u32>()
            .ok()
    };
    let (w, h) = (dimension("width"), dimension("height"));
    if w.is_some_and(|x| x < 48) || h.is_some_and(|y| y < 48) {
        return Some(());
    }
    let alt = d.attribute(n, "alt").unwrap_or("").trim();
    let src = ["src", "data-src", "data-original"]
        .into_iter()
        .filter_map(|a| d.attribute(n, a).and_then(web_reference))
        .find(|s| !s.starts_with('#'));
    let Some(src) = src else {
        if !alt.is_empty() {
            out.push_str("<small>");
            escape(out, alt)?;
            out.push_str("</small>");
        }
        return Some(());
    };
    // Keep declared aspect ratios inside the reading column and the
    // renderer’s maximum image height, even for portrait photographs.
    let (mut width, mut height) = match (w, h) {
        (Some(w), Some(h)) => (w as u64, h as u64),
        _ => (314, 177),
    };
    if width > 314 {
        height = height * 314 / width;
        width = 314;
    }
    if height > 450 {
        width = width * 450 / height;
        height = 450;
    }
    write!(
        out,
        "<img width=\"{}\" height=\"{}\" src=\"",
        width.max(1),
        height.max(1)
    )
    .ok()?;
    escape(out, src)?;
    out.push_str("\" alt=\"");
    escape(out, alt)?;
    out.push_str("\">");
    Some(())
}

enum Event {
    Visit(usize, bool),
    End(&'static str),
    EndBlock(&'static str, usize, usize, usize),
}

// A publisher may put the standfirst and first photo in the article's
// header. Accept only a titled header in the story and reapply the SDK's
// clutter checks to its previously skipped children.
fn restore_header(d: &dom::Document, selection: &mut reader::Selection) {
    let Some(h1) = d.find(selection.root, "h1") else {
        return;
    };
    let mut n = d.node(h1).parent;
    while n != 0 && n != selection.root {
        if d.name(n) == "header"
            && d.attribute(n, "hidden").is_none()
            && d.attribute(n, "aria-hidden") != Some("true")
            && d.attribute(n, "role") != Some("banner")
            && (d.name(d.node(n).parent) == "article" || d.name(selection.root) == "article")
        {
            selection.skip[n] = false;
            let mut children = d.node(n).children.clone();
            while let Some(c) = children.pop() {
                selection.skip[c] = d.is_element(c) && reader::clutter(d, c);
                if !selection.skip[c] {
                    children.extend_from_slice(&d.node(c).children);
                }
            }
            break;
        }
        n = d.node(n).parent;
    }
}

fn lead_figure(d: &dom::Document, root: usize) -> Option<usize> {
    // Restrict out-of-body photos to a labelled post image on a single story.
    // Never fetch a marketing og:image from the page metadata.
    if (1..=d.nodes.len())
        .filter(|&n| d.name(n) == "h1")
        .take(2)
        .count()
        != 1
    {
        return None;
    }
    (1..root).rev().find(|&n| {
        if d.name(n) != "figure"
            || !d.attribute(n, "class").is_some_and(|c| {
                c.split_whitespace().any(|t| {
                    matches!(
                        t,
                        "wp-block-post-featured-image" | "article-hero" | "lead-image"
                    )
                })
            })
        {
            return false;
        }
        let mut p = n;
        while p != 0 {
            if p == root || reader::clutter(d, p) {
                return false;
            }
            p = d.node(p).parent;
        }
        true
    })
}

/// The body contains allowlisted markup. Metadata stays plain text until
/// presentation, and no part of the source DOM needs to survive extraction.
pub(super) struct Article {
    pub title: String,
    pub byline: Option<String>,
    pub words: usize,
    pub body: String,
}

pub(super) fn extract(d: &dom::Document) -> Option<Article> {
    let mut article = reader::select(d);
    restore_header(d, &mut article);
    let mut out = String::new();
    let mut blocks = 0;
    let mut words = 0usize;
    let mut prose = false;
    let mut stack = vec![Event::Visit(article.root, false)];
    if let Some(figure) = lead_figure(d, article.root) {
        stack.push(Event::Visit(figure, false));
    }
    let mut images = 0;
    let mut last_photo = None;
    let mut links = 0;
    let mut paragraphs = 0;
    let mut introduction = None;
    let mut prose_chars = 0;
    let mut depth = 0;
    let mut stories = 0;
    let mut after_heading = false;
    while let Some(event) = stack.pop() {
        if out.len() > ARTICLE_LIMIT {
            return None;
        }
        let (n, inside) = match event {
            Event::End(tag) => {
                if tag == "a" {
                    links -= 1;
                }
                write!(out, "</{tag}>").ok()?;
                continue;
            }
            Event::EndBlock(tag, begin, start_words, start_images) => {
                if matches!(tag, "p" | "pre" | "blockquote") {
                    depth -= 1;
                }
                if words == start_words && images == start_images {
                    out.truncate(begin);
                } else {
                    write!(out, "</{tag}>").ok()?;
                }
                continue;
            }
            Event::Visit(n, inside) => (n, inside),
        };
        if n != article.root && article.skip[n] {
            continue;
        }
        if let dom::Kind::Text(text) = &d.node(n).kind {
            if inside {
                let clean = text.trim_matches('\u{feff}');
                words += clean.split_whitespace().count();
                if depth > 0 && links == 0 {
                    prose_chars += clean.trim().chars().count();
                }
                escape(&mut out, clean)?;
            }
            continue;
        }
        let name = d.name(n);
        let mut readable = inside;
        match name {
            "article" => stories += 1,
            "img" => {
                // Keep just one of the desktop/mobile variants of a figure.
                if let Some(src) = d
                    .attribute(n, "src")
                    .filter(|v| !v.starts_with("data:") && !v.is_empty())
                    && last_photo == Some((src, words))
                {
                    continue;
                }
                let before = out.len();
                image(&mut out, d, n)?;
                if out.len() != before {
                    last_photo = d.attribute(n, "src").map(|src| (src, words));
                }
                images += usize::from(out.len() != before);
            }
            "br" if inside => out.push_str("<br>"),
            "a" => {
                // Keep linked figures even when the anchor is outside a paragraph.
                if let Some(href) = d.attribute(n, "href").and_then(web_reference) {
                    out.push_str("<a href=\"");
                    escape(&mut out, href)?;
                    out.push_str("\">");
                    stack.push(Event::End("a"));
                    links += 1;
                    readable |= after_heading;
                }
            }
            "strong" | "b" if inside => {
                out.push_str("<strong>");
                stack.push(Event::End("strong"));
            }
            "h1" if d
                .text(n)
                .split_whitespace()
                .eq(article.title.split_whitespace()) =>
            {
                continue;
            }
            "li" if !prose
                && !after_heading
                && d.node(n).children.iter().any(|&c| d.name(c) == "a") =>
            {
                continue;
            }
            _ => {
                let tag = match name {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Some("h2"),
                    "p" => Some("p"),
                    "blockquote" => Some("blockquote"),
                    "li" => Some("li"),
                    "pre" => Some("pre"),
                    "figcaption" => Some("small"),
                    _ => None,
                };
                if let Some(tag) = tag {
                    // Some responsive templates place the same introduction
                    // above and below the lead photo. Compare only early prose
                    // and never drop an embedded image or a distinct link.
                    if tag == "p"
                        && paragraphs < 4
                        && d.find(n, "img").is_none()
                        && d.find(n, "a").is_none()
                    {
                        let text = d.text(n);
                        let summary =
                            text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
                        if (40..=1200).contains(&summary.len()) {
                            if introduction.as_deref() == Some(summary) {
                                continue;
                            }
                            if introduction.is_none() {
                                introduction = Some(summary.to_owned());
                            }
                        }
                    }
                    blocks += 1;
                    if blocks > 1500 {
                        return None;
                    }
                    after_heading = tag == "h2";
                    if matches!(tag, "p" | "pre" | "blockquote") {
                        prose = true;
                        paragraphs += 1;
                        depth += 1;
                    }
                    readable = true;
                    stack.push(Event::EndBlock(tag, out.len(), words, images));
                    write!(out, "<{tag} id=\"b{blocks}\">").ok()?;
                }
            }
        }
        stack.extend(
            d.node(n)
                .children
                .iter()
                .rev()
                .map(|&child| Event::Visit(child, readable)),
        );
    }
    // Reject menu, search and card collections. Short, explicitly marked
    // articles can still be valid. Count prose rather than headlines or links.
    if !prose
        || words == 0
        || stories > 2
        || prose_chars == 0
        || (stories == 0 && (prose_chars < 100 || paragraphs < 2))
    {
        return None;
    }
    Some(Article {
        title: article.title,
        byline: article.byline,
        words,
        body: out,
    })
}
