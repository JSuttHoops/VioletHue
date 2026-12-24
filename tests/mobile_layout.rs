//! Exercise the portable renderer without network access, using real glyph metrics.
use engine::layout::{Item, Layout};
use violethue::web::fixture_layout;

fn at(page: &Layout, word: &str) -> (i32, i32) {
    page.items
        .iter()
        .find_map(|item| match item {
            Item::Text {
                x, baseline, text, ..
            } if text == word => Some((*x, *baseline)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing word {word:?}"))
}

#[test]
fn hamburger_hit_box_tracks_fixed_headers_without_growing_to_viewport_height() {
    let (mut p, _) = fixture_layout(
        r#"<style>body{margin:0}header{display:flex;align-items:center;
        height:54px;position:fixed;top:0;width:100%}nav{position:relative;height:100%;display:flex;align-items:center}
        </style><header><nav><button aria-controls=q>Menu</button></nav><a href='/'>Logo</a></header>
        <nav hidden id=q><a href=/a>Topic</a></nav><main>Content</main>"#,
    );
    assert!(at(&p, "Logo").1 < 104);
    assert_eq!(p.menu_at(38, 54), Some(0));
    assert_eq!(p.menu_at(96, 54), None);
    p.place_pinned(420, 1000);
    assert_eq!(p.menu_at(38, 474), Some(0));
    assert_eq!(p.menu_at(38, 54), None);
}

#[test]
fn logical_sizes_insets_and_text_transforms_follow_the_cascade() {
    let (p, _) = fixture_layout(
        r#"<style>html{font-size:62.5%}body{margin:0}
        div{position:relative;inline-size:32rem;block-size:10rem}span{position:absolute;
        inline-size:8rem;inset-inline:auto 1rem;inset-block-start:25%;text-transform:uppercase}
        em{text-transform:lowercase}b{text-transform:capitalize}</style>
        <div><span>note</span></div><em>ABC</em> <b>new story</b>"#,
    );
    let (x, y) = at(&p, "NOTE");
    assert_eq!(x, 460);
    assert!((50..104).contains(&y));
    assert!(at(&p, "abc").1 >= 200);
    assert_eq!(at(&p, "New").1, at(&p, "Story").1);
}

#[test]
fn escaped_utf8_and_base64_masks_use_the_static_svg_decoder() {
    use base64::Engine;
    let xml = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0L10 5L0 10Z"/></svg>"#;
    let encoded = base64::engine::general_purpose::STANDARD.encode(xml);
    let escaped = xml.replace('"', "\\\"");
    let html = format!(
        r#"<style>i,b{{display:inline-block;inline-size:20px;block-size:20px;background-color:blue}}
    i{{mask-image:url("data:image/svg+xml;utf8,{escaped}")}} b{{mask:url(data:image/svg+xml;base64,{encoded})}}</style><i></i><b></b>"#
    );
    let (p, _) = fixture_layout(&html);
    assert_eq!(violethue::web::fixture_pictures(&p).len(), 2);
}

#[test]
fn alignment_and_legacy_grid_gutters_use_measured_boxes() {
    let (p, _) = fixture_layout(
        r#"<style>body{margin:0}main{display:grid;grid-template-columns:1fr 1fr;
        grid-gap:15px;place-items:center start}b{inline-size:40px;place-self:start end}
        div{display:flex;height:100px}small{align-self:end}</style>
        <main><b>End</b><span>Next</span></main><div><span>High</span><small>Low</small></div>"#,
    );
    assert!((260..270).contains(&at(&p, "End").0));
    assert_eq!(at(&p, "Next").0, 375);
    assert!(at(&p, "Low").1 > at(&p, "High").1 + 90);
}

#[test]
fn generated_mask_and_text_stay_on_the_same_line_as_their_flex_labels() {
    let (p, _) = fixture_layout(
        r#"<style>body{margin:0}nav{display:flex;flex-wrap:wrap}
        span,time{display:inline-flex;align-items:center}
        span::after{content:'';mask:url("data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20viewBox='0%200%2010%2010'%3E%3Cpath%20d='M0%200L10%205L0%2010Z'/%3E%3C/svg%3E");width:6px;height:6px;background-color:red;margin:0 8px}
        time::before{content:'\2022';margin:0 8px}</style>
        <nav><span><a href=/b>Topic</a></span><time><i>Today</i></time></nav>"#,
    );
    assert_eq!(p.images.len(), 1);
    assert!(p.images[0].mask.is_some());
    assert_eq!(violethue::web::fixture_pictures(&p).len(), 1);
    assert!(p.images[0].rect.y0 < at(&p, "Topic").1);
    assert!(at(&p, "•").1.abs_diff(at(&p, "Today").1) < 8);
}

#[test]
fn auto_placed_grid_has_real_rows_spans_and_anchor_positions() {
    let (p, _) = fixture_layout(
        include_str!("visual/tracks.html")
            .replace("<aside>", "<aside id=wide>")
            .as_str(),
    );
    let (x, y) = at(&p, "01");
    let (x2, y2) = at(&p, "02");
    assert!(x2 > x + 200);
    assert_eq!(y, y2);
    let (wide, mid) = at(&p, "From");
    assert!(wide < x2 && mid > y);
    assert!((y..mid).contains(&p.anchors["wide"]));
    assert_eq!(at(&p, "03").1, at(&p, "04").1);
    assert!(at(&p, "04").1 > mid);
}

#[test]
fn positioned_links_move_with_text_and_leave_no_phantom_height() {
    let html = r#"<style>body{margin:0}header{position:sticky;top:0}footer{position:fixed;bottom:0;left:0;width:100%}
        section{height:640px}article{position:relative}b{position:absolute;top:0;right:0;width:88px}</style>
        <header><a href='/top'>Top</a></header><article><b>Badge</b>Body</article>
        <section>Middle</section><section>Last</section><footer><a href='/end'>Bottom</a></footer>"#;
    let (mut page, _) = fixture_layout(html);
    let (x, y) = at(&page, "Top");
    let (bx, by) = at(&page, "Bottom");
    assert!(by > 1250 && by <= 1368);
    assert!(at(&page, "Badge").0 > 450);
    let body = at(&page, "Body");
    let (flow, _) = fixture_layout(
        &html
            .replace("<b>Badge</b>", "")
            .replace("<footer><a href='/end'>Bottom</a></footer>", ""),
    );
    assert_eq!(page.height, flow.height);
    for offset in [480, 710, 124, 0] {
        page.place_pinned(offset, 1368);
        assert_eq!(at(&page, "Top"), (x, y + offset));
        assert_eq!(at(&page, "Body"), body);
        assert_eq!(at(&page, "Bottom"), (bx, by + offset));
        assert_eq!(page.hit_link(x + 3, y + offset - 4).unwrap().1, "/top");
        assert_eq!(page.hit_link(bx + 3, by + offset - 4).unwrap().1, "/end");
    }
}

#[test]
fn cascade_and_generated_text_handle_fallbacks_and_competing_rules() {
    let html = r#"<style>:root{--space:var(--size);--size:12px;--loop:var(--loop)}
     body{margin:0}main{padding-inline:var(--space) var(--missing,4px)}
     :is(aside,main) p{margin:0;padding-left:var(--loop,5px)}
     :where(#unused,main) p{padding-left:85px}
     p::before{content:attr(data-label)}p::after{content:" end"}p::before{display:inline}
     p::after{content:" won" !important}p::after{content:" lost"}</style>
     <main><p data-label="prefix ">middle</p></main>"#;
    let (p, _) = fixture_layout(html);
    assert_eq!(at(&p, "prefix").0, 34);
    assert!(at(&p, "middle").0 > at(&p, "prefix").0);
    assert!(at(&p, "won").0 > at(&p, "middle").0);
}

#[test]
fn flex_orders_and_wraps_children_with_gaps() {
    let (p, _) = fixture_layout(
        r#"<style>body{margin:0}section{display:flex;gap:15px;flex-wrap:wrap}
        div{width:150px}div:first-child{order:2}</style>
        <section><div>Three</div><div>One</div><div>Two</div></section>"#,
    );
    assert!(at(&p, "One").0 < at(&p, "Two").0);
    assert_eq!(at(&p, "One").1, at(&p, "Two").1);
    assert!(at(&p, "Three").1 > at(&p, "Two").1 + 30);
}

#[test]
fn image_wrapper_reserves_space_for_the_caption_and_drops_empty_target_marker() {
    let (p, _) = fixture_layout(include_str!("visual/media.html"));
    assert!(p.anchors.contains_key("target"));
    assert_eq!(
        p.items
            .iter()
            .filter(|i| matches!(i, Item::Dot { .. }))
            .count(),
        1
    );
    assert_eq!(p.images.len(), 1);
    assert!(at(&p, "Twilight").1 > p.images[0].rect.y1);
}

#[test]
fn text_flex_links_are_separate_even_without_icon_fonts() {
    let html = r#"<style>nav{display:flex}.mobile\:row{padding-inline-start:13px}body{margin:0}</style>
       <nav class="mobile:row"><a href="/one">One</a><a href="/two">Two</a></nav>"#;
    let (p, _) = fixture_layout(html);
    assert_eq!(at(&p, "One").0, 26);
    assert!(p.links[1].0.x0 >= p.links[0].0.x1 + 5);
}

#[test]
fn sticky_text_stops_at_container_boundary() {
    let (mut p, _) = fixture_layout(
        "<style>body{margin:0}header{position:sticky;top:0}section{height:200px}article{height:640px}</style><section><header>Menu</header></section><article>Below</article>",
    );
    p.place_pinned(600, 500);
    assert!(at(&p, "Menu").1 <= 400);
    assert!(at(&p, "Menu").1 > 300);
}

#[test]
fn aspect_ratio_reserves_space_and_cover_fills_the_slot() {
    let (page, _) = fixture_layout(
        "<style>body{margin:0}div{position:relative;width:200px;aspect-ratio:2/1}img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover}</style><div><img width=400 height=400 src='square.png'></div><span>Next</span>",
    );
    let image = &page.images[0];
    assert!(image.cover);
    assert_eq!((image.rect.width(), image.rect.height()), (400, 200));
    assert!(at(&page, "Next").1 > image.rect.y1);
}

#[test]
fn responsive_grid_uses_the_container_width() {
    let html = "<section style='display:grid;width:190px;gap:10px;grid-template-columns:repeat(auto-fit,minmax(100px,1fr))'><div>Alpha</div><div>Beta</div></section>";
    let (small, _) = fixture_layout(html);
    let (large, _) = fixture_layout(&html.replace("190px", "300px"));
    assert!(at(&small, "Beta").1 > at(&small, "Alpha").1);
    assert_eq!(at(&large, "Beta").1, at(&large, "Alpha").1);
}

#[test]
fn large_collections_fall_back_without_losing_text() {
    let html = format!(
        "<section style='display:grid;grid-template-columns:repeat(999999,1fr)'>{}<div>Last</div></section>",
        "<div>Entry</div>".repeat(500)
    );
    let (page, _) = fixture_layout(&html);
    assert!(at(&page, "Last").1 > at(&page, "Entry").1);
}
