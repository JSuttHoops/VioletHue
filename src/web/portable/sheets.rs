//! Merge network and embedded author sheets in source order. Keep at most
//! one batch of responses while feeding the bounded rule index.
use super::{
    dom::Document,
    native::Url,
    style::{self, Stream},
};
use std::time::{Duration, Instant};

const BATCH: usize = 3;
const LIMIT: usize = 18;

pub(super) fn linked_styles(
    doc: &Document,
    base: &Url,
    policy: super::Protection,
) -> Vec<(usize, Url)> {
    let mut urls = Vec::new();
    for n in 1..=doc.nodes.len() {
        if doc.name(n) != "link"
            || doc.attribute(n, "disabled").is_some()
            || doc
                .attribute(n, "media")
                .is_some_and(|v| !style::media_applies(v))
        {
            continue;
        }
        let rel = doc.attribute(n, "rel").unwrap_or_default();
        if !rel
            .split_ascii_whitespace()
            .any(|v| v.eq_ignore_ascii_case("stylesheet"))
            || rel
                .split_ascii_whitespace()
                .any(|v| v.eq_ignore_ascii_case("alternate"))
        {
            continue;
        }
        if let Some(href) = doc.attribute(n, "href").filter(|v| !v.trim().is_empty())
            && let Some(u) = base.join(href)
            && (!base.https || u.https)
            && !u.is_private_or_local_host()
            && !policy.skip_resource(&u, super::ResourceKind::Stylesheet)
        {
            urls.push((n, u));
            if urls.len() == LIMIT {
                break;
            }
        }
    }
    urls
}

pub(super) fn assemble(
    doc: &Document,
    urls: &[(usize, Url)],
    mut fetch: impl FnMut(&[Url]) -> Vec<Option<String>>,
) -> style::Sheet {
    let mut css = Stream::new(doc);
    let start = Instant::now();
    let mut next = 0;
    let mut pending = Vec::new().into_iter();
    for n in 1..=doc.nodes.len() {
        if css.full() {
            break;
        }
        if doc.name(n) == "style" && doc.attribute(n, "media").is_none_or(style::media_applies) {
            css.push(&doc.text(n));
        } else if urls.get(next).is_some_and(|v| v.0 == n) {
            if next.is_multiple_of(BATCH) {
                // Deadline is for starting another batch. In-flight fetches
                // still obey the SDK's normal timeout and cancellation.
                let allow = next < 6 || start.elapsed() < Duration::from_millis(1800);
                if allow {
                    let batch: Vec<_> = urls[next..]
                        .iter()
                        .take(BATCH)
                        .map(|(_, u)| u.clone())
                        .collect();
                    pending = fetch(&batch).into_iter();
                }
            }
            if let Some(Some(source)) = pending.next() {
                css.push(&source);
            }
            next += 1;
        }
    }
    css.finish()
}

#[test]
fn denied_styles_do_not_consume_the_page_budget() {
    engine::register_names();
    let base = Url::parse("https://news.test/story").unwrap();
    let mut html = "<link rel=stylesheet href='/ads/slot.css'>".repeat(LIMIT);
    html += "<link rel=stylesheet href='/article.css'>";
    let doc = engine::dom::parse(&html);
    let plan = linked_styles(&doc, &base, Default::default());
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].1.path, "/article.css");
    let off = engine::shield::Protection {
        ads: false,
        ..Default::default()
    };
    assert_eq!(linked_styles(&doc, &base, off).len(), LIMIT);
}

#[test]
fn preserves_cascade_through_misses_and_late_matching_rule() {
    engine::register_names();
    let base = Url::parse("https://example.org/").unwrap();
    let mut html = String::from("<style>p{font-size:11px}</style>");
    for i in 0..24 {
        html += &format!("<link rel=stylesheet href='/{i}.css'>");
    }
    html += "<style>p{color:red}</style><p>visible</p>";
    let doc = engine::dom::parse(&html);
    let plan = linked_styles(&doc, &base, Default::default());
    assert_eq!(plan.len(), LIMIT);
    let mut index = 0;
    let sheet = assemble(&doc, &plan, |urls| {
        assert!(urls.len() <= 3);
        urls.iter()
            .map(|_| {
                index += 1;
                match index {
                    1 => Some(".unused{font-size:10px}".repeat(8250)),
                    7 => Some("p{font-size:19px;color:green}".into()),
                    _ => None,
                }
            })
            .collect()
    });
    let styles = style::compute(&doc, &sheet);
    let p = &styles[doc.find(1, "p").unwrap()];
    assert_eq!(p.color, 0xffff0000);
    assert_eq!(p.font_size, 38.);
    assert_eq!(sheet.rule_count(), 3);
}
