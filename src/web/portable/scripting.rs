//! Inspect the parsed document before article substitution or linked CSS.
//! Text in comments, examples, templates and structured data is inert.
use engine::dom::{Document, Kind};

fn executable(kind: &str) -> bool {
    let mime = kind.split(';').next().unwrap_or("").trim();
    [
        "",
        "module",
        "application/javascript",
        "text/javascript",
        "text/ecmascript",
        "application/ecmascript",
        "application/x-javascript",
        "text/jscript",
        "application/x-ecmascript",
        "text/x-javascript",
        "text/x-ecmascript",
        "text/livescript",
    ]
    .iter()
    .any(|s| mime.eq_ignore_ascii_case(s))
        || mime
            .get(..15)
            .is_some_and(|s| s.eq_ignore_ascii_case("text/javascript"))
            && matches!(
                mime.get(15..),
                Some("1.0" | "1.1" | "1.2" | "1.3" | "1.4" | "1.5")
            )
}

pub(super) fn needed(doc: &Document) -> bool {
    let mut stack = vec![1];
    while let Some(id) = stack.pop() {
        let node = doc.node(id);
        if let Kind::Element {
            name, attributes, ..
        } = &node.kind
        {
            if matches!(name.as_str(), "template" | "noscript") {
                continue;
            }
            if name == "script" {
                let kind = doc.attribute(id, "type").unwrap_or("").trim();
                let supported =
                    kind.eq_ignore_ascii_case("module") || doc.attribute(id, "nomodule").is_none();
                if supported && executable(kind) {
                    let external = ["src", "href", "xlink:href"].iter().any(|attr| {
                        doc.attribute(id, attr)
                            .is_some_and(|v| !v.trim().is_empty())
                    });
                    let inline=node.children.iter().any(|&n| {
                        matches!(&doc.node(n).kind,Kind::Text(text) if !text.trim().is_empty())
                    });
                    if external || inline {
                        return true;
                    }
                }
                continue;
            }
            if attributes.iter().any(|(key, val)| {
                let v = val.trim();
                !v.is_empty()
                    && (matches!(
                        key.as_str(),
                        "onclick"
                            | "ondblclick"
                            | "oninput"
                            | "onchange"
                            | "onload"
                            | "onerror"
                            | "onsubmit"
                            | "onfocus"
                            | "onblur"
                            | "onkeydown"
                            | "onkeyup"
                            | "onpointerdown"
                            | "onpointerup"
                            | "ontouchstart"
                            | "ontouchend"
                            | "onmouseover"
                            | "onmousedown"
                            | "onmouseup"
                            | "onscroll"
                            | "onbeforeinput"
                            | "ontoggle"
                    ) || (key == "href"
                        && v.get(..11)
                            .is_some_and(|p| p.eq_ignore_ascii_case("javascript:"))))
            }) {
                return true;
            }
        }
        stack.extend(node.children.iter().rev().copied());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_executable_content_without_matching_data_or_examples() {
        engine::register_names();
        for html in [
            "<script>document.title='works'</script>",
            "<SCRIPT defer SRC=/assets/app.js></SCRIPT>",
            "<script type=module src=/app></script>",
            "<script type='text/javascript; charset=utf-8'>start()</script>",
            "<button onclick='openMenu()'>Open</button>",
            "<a href='JavaScript:toggle()'>Menu</a>",
        ] {
            assert!(
                needed(&engine::dom::parse_with_scripting(html, true)),
                "{html}"
            );
        }
        for html in [
            "<!-- <script src='/tracker'></script> --><article>hello</article>",
            "<pre>&lt;script&gt;example&lt;/script&gt;</pre>",
            "<script type='application/ld+json'>{}</script>",
            "<script type='application/json'>[1]</script>",
            "<template><script src=/x></script></template>",
            "<noscript><script src=/x></script></noscript>",
            "<script nomodule src='/old.js'></script><script>  </script>",
            "<div once='hello'></div>",
        ] {
            assert!(
                !needed(&engine::dom::parse_with_scripting(html, true)),
                "{html}"
            );
        }
    }

    #[test]
    fn ready_at_navigation_controls_the_parser_handoff() {
        use super::super::{Delivery, read};
        use std::sync::{Arc, atomic::AtomicU64};
        let job = Arc::new(AtomicU64::new(1));
        let load =
            |page, ready| read(None, page, &job, 1, false, Default::default(), &[], ready).unwrap();
        assert!(matches!(load("violethue://guide", true), Delivery::Html(_)));
        assert!(matches!(
            load("violethue://check", false),
            Delivery::Html(_)
        ));
        assert!(
            matches!(load("violethue://check",true),Delivery::Script(url) if url=="violethue://check")
        );
    }
}
