//! A narrow library target for the browser shipped in VioletOS.
//! Use the pinned implementation directly so platform fixes stay reviewable.
pub use violet;

mod names {
    #![allow(non_upper_case_globals)]
    include!(concat!(env!("OUT_DIR"), "/names.rs"));
}

pub fn register_names() {
    static REGISTER: std::sync::Once = std::sync::Once::new();
    REGISTER.call_once(|| names::register(&mut ak_runtime::intern_str));
}

#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/ak_runtime.rs"]
pub mod ak_runtime;
pub mod dom {
    include!(concat!(env!("OUT_DIR"), "/dom.rs"));

    // Only used after selector matching. The SDK still owns construction,
    // index validity, node limits and every source node.
    impl Document {
        #[cfg(feature = "media")]
        pub fn play_link(&mut self, id: usize, url: String) {
            if self.nodes.len() >= MAX_DOM_NODES || self.name(id) != "video" {
                return;
            }
            let node = &mut self.nodes[id - 1];
            node.kind = Kind::Element {
                html: true,
                name: "a".into(),
                attributes: vec![
                    ("href".into(), url),
                    (
                        "style".into(),
                        "display:block;padding:14px;background:#eee8ff;color:#5931c8".into(),
                    ),
                ],
            };
            node.children.clear();
            self.decorate(id, Kind::Text("Play video".into()), false);
        }
        pub(crate) fn decorate(&mut self, parent: usize, kind: Kind, before: bool) -> usize {
            let id = self.create(kind);
            self.nodes[id - 1].parent = parent;
            let children = &mut self.nodes[parent - 1].children;
            if before {
                children.insert(0, id);
            } else {
                children.push(id);
            }
            id
        }
    }
    #[test]
    fn sdk_dom_changes_only_the_scripting_flag_and_keeps_it_off_by_default() {
        let stock = include_str!("../build/sdk/apps/open/ladybird/src/dom.rs");
        assert_eq!(
            include_str!(concat!(env!("OUT_DIR"), "/dom.rs"))
                .replacen(
                    "pub fn parse(html: &str) -> Document { parse_with_scripting(html, false) }
         pub fn parse_with_scripting(html: &str, scripting: bool) -> Document {",
                    "pub fn parse(html: &str) -> Document {",
                    1,
                )
                .replacen(
                    "rust_html_parser_run_document(parser, tokenizer, host, scripting, true, false)",
                    "rust_html_parser_run_document(parser, tokenizer, host, false, true, false)",
                    1,
                ),
            stock
                .lines()
                .skip_while(|l| l.starts_with("//!"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/hydrate.rs"]
pub mod hydrate;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/image.rs"]
pub mod image;
mod mobile;
mod tracks;
pub mod layout {
    include!(concat!(env!("OUT_DIR"), "/layout.rs"));
    include!("placement.rs");
}
#[cfg(all(feature = "media", any(test, ladybird_video)))]
mod av_clock;
mod rule_key;
pub mod shield;
#[cfg(feature = "media")]
#[allow(dead_code)]
pub mod video {
    include!(concat!(env!("OUT_DIR"), "/video.rs"));
}
#[allow(dead_code)]
pub mod net {
    include!(concat!(env!("OUT_DIR"), "/net.rs"));
}
pub mod reader {
    include!(concat!(env!("OUT_DIR"), "/reader.rs"));

    pub struct Selection {
        pub root: usize,
        pub skip: Vec<bool>,
        pub title: String,
        pub byline: Option<String>,
    }

    pub fn select(doc: &Document) -> Selection {
        let (root, skip) = find_content_root(doc);
        Selection {
            root,
            skip,
            title: extract_title(doc, root),
            byline: extract_byline(doc),
        }
    }

    pub fn clutter(doc: &Document, node: usize) -> bool {
        is_clutter_node(doc, node)
    }

    #[test]
    fn reader_body_matches_stock() {
        let stock = include_str!("../build/sdk/apps/open/ladybird/src/reader.rs");
        assert_eq!(
            include_str!(concat!(env!("OUT_DIR"), "/reader.rs")),
            stock
                .lines()
                .skip_while(|line| line.starts_with("//!"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
pub mod style {
    include!(concat!(env!("OUT_DIR"), "/style.rs"));
    include!("responsive.rs");
    include!("cascade.rs");
    include!("generated.rs");
}
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/url.rs"]
pub mod url;

// The Windows linker may retain AK's acosh object, even though the HTML
// tokenizer never calls it. Supply its standard libm dependencies on Windows
// where we have no CMake-built LibAK. Neither symbol enters a phone binary.
#[cfg(target_os = "windows")]
mod host_math {
    #[unsafe(no_mangle)]
    pub extern "C" fn ladybird_math_log(x: f64) -> f64 {
        x.ln()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn ladybird_math_log1p(x: f64) -> f64 {
        x.ln_1p()
    }
}
