//! Remove explicit ad containers before style discovery, Reader and layout.
//! Keep node handles stable. Descendants become inert even for linear DOM scans.
use engine::dom::{Document, Kind};

fn slot_marker(name: &str) -> bool {
    matches!(
        name,
        "adsbygoogle"
            | "ad-slot"
            | "ad_slot"
            | "ad-unit"
            | "ad-banner"
            | "ad-placement"
            | "ad-wrapper"
            | "ad-container"
            | "ad-placeholder"
            | "advertisement"
            | "advertisement-container"
            | "advert-slot"
            | "banner-ad"
            | "display-ad"
            | "google-auto-placed"
            | "sponsored-ad"
    ) || name.starts_with("div-gpt-ad-")
        || name.starts_with("google_ads_iframe_")
}

fn ad_slot(doc: &Document, id: usize) -> bool {
    if !matches!(
        doc.name(id),
        "div"
            | "aside"
            | "section"
            | "iframe"
            | "ins"
            | "figure"
            | "span"
            | "li"
            | "amp-ad"
            | "ad-slot"
    ) {
        return false;
    }
    matches!(doc.name(id), "amp-ad" | "ad-slot")
        || doc.attribute(id, "data-ad-slot").is_some()
        || doc.attribute(id, "data-ad-unit").is_some()
        || doc.attribute(id, "id").is_some_and(slot_marker)
        || doc
            .attribute(id, "class")
            .is_some_and(|s| s.split_ascii_whitespace().any(slot_marker))
        || doc
            .attribute(id, "aria-label")
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("advertisement"))
}

pub(super) fn hide_slots(doc: &mut Document) {
    let mut stack = Vec::new();
    for id in 1..=doc.nodes.len() {
        if !ad_slot(doc, id) {
            continue;
        }
        stack.push(id);
        while let Some(next) = stack.pop() {
            let node = &mut doc.nodes[next - 1];
            node.kind = Kind::Comment;
            stack.append(&mut node.children);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_slots_disappear_including_nested_resources() {
        engine::register_names();
        let mut doc = engine::dom::parse(
            r#"<main><h1>Advertising guide</h1>
            <aside class="box ad-slot mobile"><a href="/offer">Offer</a><img src="x">
            <link rel="stylesheet" href="/offer.css"></aside>
            <ins data-ad-slot="1">Banner</ins><div id="div-gpt-ad-ab">Ad</div>
            <div class="adventure">Adventure</div><article class="ad-slot">Story</article>
            <aside>Related</aside></main>"#,
        );
        let count = doc.nodes.len();
        hide_slots(&mut doc);
        let text = doc.text(engine::dom::DOCUMENT);
        assert!(text.contains("Story") && text.contains("Adventure") && text.contains("Related"));
        assert!(!text.contains("Offer") && !text.contains("Banner"));
        assert!(!(1..=count).any(|id| matches!(doc.name(id), "link" | "img")));
        assert_eq!(count, doc.nodes.len());
    }
}
