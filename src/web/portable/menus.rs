//! A small adapter for navigation already present in the document.
//! Never run event handlers or guess links from scripts or publisher names.
use super::resolve;
use crate::web::SiteLinks;
use engine::{
    dom::{Document, Kind},
    style::{Display, Style},
};
use std::collections::HashMap;

const MAX_MENUS: usize = 8;
const MAX_LINKS: usize = 64;

fn tokens(d: &Document, n: usize, words: &[&str]) -> bool {
    ["aria-label", "title", "id", "class"]
        .iter()
        .filter_map(|k| d.attribute(n, k))
        .flat_map(|v| v.split(|c: char| !c.is_alphanumeric()))
        .any(|v| words.iter().any(|w| v.eq_ignore_ascii_case(w)))
}
fn landmark(d: &Document, n: usize) -> bool {
    d.name(n) == "nav"
        || matches!(
            d.attribute(n, "role"),
            Some("navigation" | "menu" | "menubar")
        )
}
fn parents(d: &Document, n: usize) -> impl Iterator<Item = usize> + '_ {
    std::iter::successors(Some(n), move |&p| {
        Some(d.node(p).parent).filter(|&x| x != 0)
    })
    .take(48)
}
fn banner(d: &Document, n: usize) -> Option<usize> {
    parents(d, n).find(|&p| d.name(p) == "header" || d.attribute(p, "role") == Some("banner"))
}
fn only(mut iter: impl Iterator<Item = usize>) -> Option<usize> {
    let first = iter.next()?;
    iter.next().is_none().then_some(first)
}
// Bounded traversal, including unusually wide lists and nested markup.
fn subtree(d: &Document, root: usize, limit: usize) -> impl Iterator<Item = usize> + '_ {
    let mut todo = vec![root];
    std::iter::from_fn(move || {
        let n = todo.pop()?;
        if !matches!(d.name(n), "template" | "script" | "style" | "noscript") {
            todo.extend(
                d.node(n)
                    .children
                    .iter()
                    .take(limit.saturating_sub(todo.len()))
                    .rev()
                    .copied(),
            );
            Some(n)
        } else {
            Some(0)
        }
    })
    .take(limit)
    .filter(|&i| i != 0)
}
fn label(d: &Document, n: usize) -> String {
    let mut text = String::new();
    if let Some(value) = d.attribute(n, "aria-label") {
        text.extend(value.chars().take(120));
    }
    if text.trim().is_empty() {
        for child in subtree(d, n, 64) {
            if let Kind::Text(t) = &d.node(child).kind {
                text.extend(t.chars().take(120));
                if text.len() >= 120 {
                    break;
                }
            }
        }
    }
    if text.trim().is_empty()
        && let Some(value) = d
            .attribute(n, "title")
            .or_else(|| subtree(d, n, 32).find_map(|i| d.attribute(i, "alt")))
    {
        text.extend(value.chars().take(120));
    }
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect()
}

fn links(d: &Document, root: usize, base: &str, budget: &mut usize) -> SiteLinks {
    let mut out = Vec::new();
    for n in subtree(d, root, 3000)
        .filter(|&i| d.name(i) == "a")
        .take(192)
    {
        let Some(href) = d
            .attribute(n, "href")
            .map(str::trim)
            .filter(|v| !v.is_empty() && *v != "#" && v.len() <= 2048)
        else {
            continue;
        };
        let Some(url) = resolve(base, href) else {
            continue;
        };
        if out.iter().any(|(_, u)| *u == url) {
            continue;
        }
        let title = label(d, n);
        let cost = url.len() + title.len();
        if title.is_empty() || cost > *budget {
            continue;
        }
        *budget -= cost;
        out.push((title, url));
        if out.len() == MAX_LINKS {
            break;
        }
    }
    out.into()
}

fn target(
    d: &Document,
    n: usize,
    ids: &HashMap<&str, usize>,
    navs: &[usize],
) -> Option<(usize, usize)> {
    let tag = d.name(n);
    let parent = d.node(n).parent;
    if parent == 0
        || d.attribute(n, "disabled").is_some()
        || d.attribute(n, "aria-disabled") == Some("true")
        || d.attribute(n, "form").is_some()
        || parents(d, parent).any(|p| matches!(d.name(p), "a" | "form" | "template" | "button"))
        || tokens(
            d,
            n,
            &[
                "close",
                "dismiss",
                "user",
                "account",
                "profile",
                "search",
                "share",
                "comments",
                "notifications",
            ],
        )
    {
        return None;
    }
    let id = |key: &str| ids.get(key).copied().filter(|&x| x != 0);
    if tag == "label" {
        let check = id(d.attribute(n, "for")?)?;
        if d.name(check) != "input"
            || d.attribute(check, "type") != Some("checkbox")
            || !tokens(
                d,
                check,
                &["menu", "nav", "navigation", "hamburger", "drawer"],
            )
            || tokens(d, check, &["user", "account", "profile"])
        {
            return None;
        }
        if let Some(nav) = parents(d, parent).find(|&p| landmark(d, p)) {
            return Some((n, nav));
        }
    }
    let details = tag == "summary" && d.name(parent) == "details";
    let hint = tokens(
        d,
        n,
        &[
            "menu",
            "hamburger",
            "nav",
            "navigation",
            "drawer",
            "sections",
            "navbar",
            "sidenav",
            "menubar",
        ],
    ) || d.attribute(n, "aria-haspopup") == Some("menu")
        || (matches!(tag, "button" | "summary")
            && label(d, n).split_whitespace().take(4).any(|s| {
                ["menu", "navigation", "sections", "☰"]
                    .iter()
                    .any(|t| s.eq_ignore_ascii_case(t))
            }));
    if details && (hint || d.find(parent, "nav").is_some()) && d.attribute(parent, "open").is_none()
    {
        return Some((n, parent));
    }
    // An explicit reference must be unambiguous, even in malformed pages.
    for key in [
        "aria-controls",
        "popovertarget",
        "data-bs-target",
        "data-target",
    ] {
        if let Some(value) = d.attribute(n, key) {
            let root = id(value.trim().trim_start_matches('#'))?;
            if !hint && !landmark(d, root) && !tokens(d, root, &["menu", "nav", "navigation"]) {
                return None;
            }
            return Some((n, root));
        }
    }
    if !hint && tag != "label" {
        return None;
    }
    if let Some(sibling) = only(d.node(parent).children.iter().copied().filter(|&c| {
        c != n
            && ((landmark(d, c)
                && !tokens(
                    d,
                    c,
                    &["social", "share", "account", "utility", "user", "language"],
                ))
                || d.attribute(c, "aria-hidden") == Some("true")
                    && tokens(d, c, &["menu", "drawer", "navigation"])
                || d.attribute(c, "x-cloak").is_some() && d.find(c, "nav").is_some())
    })) {
        return Some((n, sibling));
    }
    let header = banner(d, n)?;
    let candidates = || {
        navs.iter().copied().filter(|&p| {
            banner(d, p) == Some(header)
                && !tokens(
                    d,
                    p,
                    &["social", "share", "account", "utility", "user", "language"],
                )
                && !parents(d, n).any(|i| i == p)
        })
    };
    let best = only(candidates().filter(|&nav| {
        parents(d, nav).take_while(|&p| p != header).any(|p| {
            tokens(
                d,
                p,
                &[
                    "aside",
                    "drop",
                    "drawer",
                    "mobile",
                    "offcanvas",
                    "hamburger",
                ],
            )
        })
    }))
    .or_else(|| only(candidates()))?;
    Some((n, best))
}

// Some sites ship desktop and mobile header variants side by side.
// Require two otherwise unstyled wrappers, matching linked wordmarks,
// and a single short list on the desktop side. Never merge arbitrary navs.
fn split_header(d: &Document, styles: &[Style], button: usize) -> Option<(usize, usize)> {
    let logo = |root| {
        let a = subtree(d, root, 48).find(|&n| d.name(n) == "a")?;
        let img = subtree(d, a, 12).find(|&n| d.name(n) == "img")?;
        Some((d.attribute(a, "href")?, d.attribute(img, "src")?))
    };
    for right in parents(d, button).skip(1).take(5) {
        let row = d.node(right).parent;
        if row == 0
            || !matches!(d.name(row), "header" | "div" | "section")
            || styles[row].display != Display::Block
            || d.node(row).children.len() > 8
        {
            continue;
        }
        let mut children = d
            .node(row)
            .children
            .iter()
            .copied()
            .filter(|&n| d.is_element(n));
        let Some(left) = children.next() else {
            continue;
        };
        if children.next() != Some(right)
            || children.next().is_some()
            || styles[left].display != Display::Block
            || styles[right].display != Display::Block
        {
            continue;
        }
        let Some(mark) = logo(right) else {
            continue;
        };
        if logo(left) != Some(mark) {
            continue;
        }
        let list = only(
            subtree(d, left, 128).filter(|&n| d.name(n) == "ul" && landmark(d, d.node(n).parent)),
        )?;
        return Some((list, row));
    }
    None
}

// A missing responsive stylesheet can expose a tall fallback list alongside
// its drawer. Promote its simple section links to the start of that drawer.
// Keep every interactive control and every destination on at least one surface.
fn compact_navigation(
    d: &Document,
    styles: &mut [Style],
    button: usize,
    links: &mut SiteLinks,
    base: &str,
    budget: &mut usize,
) {
    use engine::style::{AlignItems, JustifyContent};
    let Some((list, bar)) = parents(d, button)
        .take(5)
        .find(|&p| d.name(p) == "ul")
        .map(|list| (list, list))
        .or_else(|| split_header(d, styles, button))
    else {
        return;
    };
    if styles[list].display != Display::Block
        || !landmark(d, d.node(list).parent)
        || d.node(list).children.len() > 48
    {
        return;
    }
    let mut sections = Vec::new();
    let mut logo = bar != list;
    for &item in &d.node(list).children {
        if parents(d, button).any(|n| n == item) {
            continue;
        }
        if d.find(item, "img").is_some() {
            logo = true;
            continue;
        }
        if d.name(item) != "li"
            || ["input", "button", "form"]
                .iter()
                .any(|tag| d.find(item, tag).is_some())
        {
            continue;
        }
        let Some(a) = only(subtree(d, item, 64).filter(|&n| d.name(n) == "a")) else {
            continue;
        };
        let Some(url) = d.attribute(a, "href").and_then(|h| resolve(base, h)) else {
            continue;
        };
        let title = label(d, a);
        if !title.is_empty() {
            sections.push((item, title, url));
        }
    }
    if !logo || sections.len() < 3 {
        return;
    }
    // Priority goes to the same primary sections that were visible on
    // the page. A long drawer may have already reached its item limit.
    let mut promoted = Vec::new();
    for (item, title, url) in sections {
        if promoted.iter().any(|(_, u)| *u == url) {
            styles[item].display = Display::None;
            continue;
        }
        // Reuse the allocation budget for a matching destination, but
        // keep the visible section's own label and order.
        let previous = links
            .iter()
            .find(|(_, u)| *u == url)
            .map_or(0, |(s, u)| s.len() + u.len());
        let cost = title.len() + url.len();
        if cost > *budget + previous {
            continue;
        }
        *budget = *budget + previous - cost;
        promoted.push((title, url));
        styles[item].display = Display::None;
    }
    for pair in links.iter() {
        if promoted.len() == MAX_LINKS {
            break;
        }
        if !promoted.iter().any(|(_, u)| u == &pair.1) {
            promoted.push(pair.clone());
        }
    }
    *links = promoted.into();
    if bar != list {
        styles[list].margin_top = 0.;
        styles[list].margin_bottom = 0.;
        styles[list].padding_left = 0.;
    }
    let row = &mut styles[bar];
    row.display = Display::Flex;
    row.flex_wrap = true;
    row.padding_left = 16.;
    row.padding_right = 16.;
    row.justify_content = JustifyContent::SpaceBetween;
    row.align_items = AlignItems::Center;
    for &child in &d.node(list).children {
        styles[child].bullets = false;
    }
}

pub(super) fn discover(d: &mut Document, styles: &mut [Style], base: &str) -> Vec<SiteLinks> {
    let mut ids = HashMap::new();
    let mut navs = Vec::new();
    let mut triggers = Vec::new();
    for (n, s) in styles.iter().enumerate().skip(1) {
        if !d.is_element(n) {
            continue;
        }
        if landmark(d, n) && navs.len() < 128 {
            navs.push(n);
        }
        if triggers.len() >= 128 || s.display == Display::None || s.visibility_hidden {
            continue;
        }
        let tag = d.name(n);
        let candidate = match tag {
            "button" | "summary" => true,
            "label" => d.attribute(n, "for").is_some(),
            "a" if d
                .attribute(n, "href")
                .is_some_and(|v| !matches!(v, "" | "#")) =>
            {
                false
            }
            "span" | "div" | "a" => {
                d.attribute(n, "role") == Some("button")
                    || tokens(d, n, &["hamburger"])
                    || (tokens(d, n, &["toggle", "opener", "trigger"])
                        && tokens(d, n, &["menu", "nav", "navigation", "drawer", "navbar"]))
            }
            _ => false,
        };
        if candidate {
            triggers.push(n);
        }
    }
    // Build the ID index only for pages with referenced targets.
    if triggers.iter().any(|&n| {
        [
            "for",
            "aria-controls",
            "data-target",
            "data-bs-target",
            "popovertarget",
        ]
        .iter()
        .any(|k| d.attribute(n, k).is_some())
    }) {
        for n in 1..=d.nodes.len() {
            if let Some(id) = d.attribute(n, "id").filter(|v| !v.is_empty()) {
                ids.entry(id).and_modify(|v| *v = 0).or_insert(n);
            }
        }
    }
    let mut bindings = Vec::new();
    let mut targets = Vec::new();
    let mut menus = Vec::new();
    let mut budget = 32768;
    for n in triggers {
        if bindings.len() == MAX_MENUS || budget == 0 {
            break;
        }
        if parents(d, n)
            .any(|p| styles[p].display == Display::None || bindings.iter().any(|&(t, _)| t == p))
        {
            continue;
        }
        let Some((trigger, root)) = target(d, n, &ids, &navs) else {
            continue;
        };
        if (d.find(trigger, "a").is_some() && d.name(trigger) != "a")
            || ["form", "input", "textarea", "select"]
                .iter()
                .any(|tag| d.find(trigger, tag).is_some())
        {
            continue;
        }
        let i = if let Some(i) = targets.iter().position(|&r| r == root) {
            i
        } else {
            let links = links(d, root, base, &mut budget);
            if links.is_empty() {
                continue;
            }
            targets.push(root);
            menus.push(links);
            menus.len() - 1
        };
        bindings.push((trigger, i));
    }
    drop(ids);
    let mut shown = [false; MAX_MENUS];
    for (n, i) in bindings {
        let root = targets[i];
        if shown[i]
            && let Some(nav) = parents(d, n).find(|&p| landmark(d, p))
            && tokens(d, nav, &["sticky", "fixed"])
            && d.find(nav, "form").is_none()
            && subtree(d, nav, 256).filter(|&c| d.name(c) == "a").all(|c| {
                d.attribute(c, "href").is_some_and(|h| {
                    h == "/"
                        || resolve(base, h).is_some_and(|u| menus[i].iter().any(|(_, v)| v == &u))
                })
            })
        {
            styles[nav].display = Display::None;
            continue;
        }
        shown[i] = true;
        compact_navigation(d, styles, n, &mut menus[i], base, &mut budget);
        if parents(d, n).any(|v| v == root) {
            // Keep the path to the trigger. Suppress only the associated
            // collapsed panel, leaving other controls in its header alone.
            if matches!(d.name(root), "details" | "nav") && matches!(d.name(n), "summary" | "label")
            {
                for &c in &d.node(root).children {
                    if !parents(d, n).any(|p| p == c)
                        && (d.name(c) == "input" || d.find(c, "a").is_some() || d.name(c) == "a")
                    {
                        styles[c].display = Display::None;
                    }
                }
            }
        } else if d.attribute(root, "aria-hidden") == Some("true")
            || d.attribute(root, "popover").is_some()
            || d.attribute(root, "x-cloak").is_some()
            || d.attribute(root, "hidden").is_some()
        {
            styles[root].display = Display::None;
        }
        let bg = parents(d, n)
            .skip(1)
            .find_map(|p| styles[p].background)
            .unwrap_or(0xffffffff);
        let s = &mut styles[n];
        s.mark_menu(i as u8);
        let light = |v: u32| ((v >> 16) & 255) * 3 + ((v >> 8) & 255) * 6 + (v & 255);
        if light(s.color).abs_diff(light(bg)) < 700 {
            s.color = if light(bg) > 1275 {
                0xff1d1c20
            } else {
                0xffffffff
            };
        }
        let node = &mut d.nodes[n - 1];
        node.children.clear();
        if let Kind::Element { name, .. } = &mut node.kind {
            *name = "span".into();
        }
    }
    menus
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(html: &str) -> Vec<SiteLinks> {
        engine::register_names();
        let mut d = engine::dom::parse(html);
        let css = super::super::sheets::assemble(&d, &[], |_| vec![]);
        let mut styles = engine::style::mobile_styles(&mut d, &css, None);
        discover(&mut d, &mut styles, "https://example.org/path/story")
    }

    #[test]
    fn independent_controls_use_explicit_targets_and_safe_destinations() {
        let menus = parse(
            r##"<button aria-controls="one">Menu</button><button popovertarget="two">Other</button>
            <nav hidden id=one><a href="../news">Local <b>news</b></a><a href="/news">Again</a>
            <a href="javascript:alert(1)">Never</a><a href="file:///etc/hosts">Local</a><a href="#">Empty</a></nav>
            <nav id=two popover><a href="/science" aria-label="Science"><img src=x></a></nav>"##,
        );
        assert_eq!(menus.len(), 2);
        assert_eq!(
            &*menus[0],
            &[("Local news".into(), "https://example.org/news".into())]
        );
        assert_eq!(menus[1][0].0, "Science");
    }

    #[test]
    fn menu_must_not_capture_forms_or_guess_a_missing_or_ambiguous_target() {
        for h in [
            "<header><button>Menu</button><nav><a href=/a>A</a></nav><nav><a href=/b>B</a></nav></header>",
            "<header><button aria-controls=missing>Menu</button><nav><a href=/a>A</a></nav></header>",
            "<button aria-controls=x>Menu</button><nav id=x><a href=/a>A</a></nav><nav id=x>B</nav>",
            "<form><button>Menu</button><nav><a href=/a>A</a></nav></form>",
            "<header><a href=/help class=hamburger>Help</a><nav><a href=/a>A</a></nav></header>",
            "<header><button>Menu</button><nav><a href='javascript:void(0)'>None</a></nav></header>",
            "<button hidden aria-controls=x>Menu</button><nav id=x><a href=/a>A</a></nav>",
        ] {
            assert!(parse(h).is_empty(), "{h}");
        }
    }

    #[test]
    fn supported_relationships_do_not_depend_on_publisher_or_ids() {
        for h in [
            "<header><aside class=mobile><nav><a href=/a>A</a></nav></aside><div><div class=hamburger></div><nav class=social><a href=/b>B</a></nav></div><nav><a href=/c>C</a></nav></header>",
            "<header><button class=xyz-menu__toggle></button><section class=menu-body aria-hidden=true><a href=/a>A</a></section></header>",
            "<nav><input type=checkbox id=nav-mode><label for=nav-mode></label><div hidden><a href=/a>A</a></div></nav>",
            "<details><summary>Menu</summary><nav><a href=/a>A</a></nav></details>",
            "<button aria-label='Open Drawer' aria-controls='x:4'></button><div hidden id='x:4'><nav><a href=/a>A</a></nav></div>",
            "<header><button>Sections</button><div x-cloak><nav><a href=/a>A</a></nav></div></header>",
        ] {
            let m = parse(h);
            assert_eq!(m.len(), 1, "{h}");
            assert_eq!(m[0][0].0, "A", "{h}");
        }
    }

    #[test]
    fn tall_fallback_nav_keeps_the_wordmark_and_promotes_sections() {
        let m = parse(
            r#"<nav><ul><li><a href="/"><img src="logo.png"></a></li>
        <li><a href="/one">One</a></li><li><a href="/two">Two</a></li><li><a href="/three">Three</a></li>
        <li><button aria-controls="panel">Menu</button></li></ul></nav>
        <nav id=panel hidden><a href="/two">Second</a><a href="/four">Four</a></nav>"#,
        );
        assert_eq!(
            m[0].iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(),
            ["One", "Two", "Three", "Four"]
        );
    }

    #[test]
    fn sibling_responsive_headers_must_share_a_linked_wordmark() {
        let doc = r#"<div><div><a href="/"><img src="brand.svg"></a><nav><ul>
        <li><a href=/one>One</a></li><li><a href=/two>Two</a></li><li><a href=/three>Three</a></li>
        </ul></nav></div><div><a href="/"><img src="brand.svg"></a><button aria-controls=q>Menu</button></div></div>
        <nav hidden id=q><a href=/more>More</a></nav>"#;
        assert_eq!(parse(doc)[0][0].0, "One");
        assert_eq!(
            parse(&doc.replacen("brand.svg", "different.svg", 1))[0][0].0,
            "More"
        );
    }

    #[test]
    fn section_shortcuts_take_priority_over_a_large_drawer() {
        let body = (0..100)
            .map(|i| format!("<a href='/p/{i}'>Link {i}</a>"))
            .collect::<String>();
        let html = format!(
            "<nav><ul><li><img src='wordmark.svg'></li><li><a href=/a>A</a></li><li><a href=/b>B</a></li><li><a href=/c>C</a></li><li><button aria-controls=x>Menu</button></li></ul></nav><nav hidden id=x>{body}</nav>"
        );
        let m = parse(&html);
        assert_eq!(m[0].len(), MAX_LINKS);
        assert_eq!(m[0][0].0, "A");
        assert_eq!(m[0][3].0, "Link 0");
    }

    #[test]
    fn shared_targets_reuse_a_bounded_link_list() {
        let html = format!(
            "<button aria-controls=a>Menu</button><button aria-controls=a>Menu</button><nav id=a>{}</nav>",
            (0..240)
                .map(|i| format!("<a href='/p/{i}'>Link {i}</a>"))
                .collect::<String>()
        );
        let m = parse(&html);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].len(), MAX_LINKS);
    }
}
