// Adapted from VioletOS apps/open/ladybird/build.rs (MIT, see LICENSE-VioletOS).
//! Defines the interned tag and attribute names that Ladybird's tree builder
//! reads as `ladybird_*_tag_name_*` and `ladybird_html_attribute_name_*`.
//! In Ladybird these come from C++ (LibWeb's TagNames and AttributeNames);
//! here they are statics that `names::register` fills from the same headers
//! just before the first parse. Names short enough to fit in a pointer are
//! stored inline by AK and need no static, exactly as Ladybird's own build
//! script decides.
//!
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
mod adapt;
mod media_adapter;
mod net_adapter;
mod rule_key;

fn names(source: &str, macro_name: &str) -> Vec<(String, String)> {
    let needle = format!("{macro_name}(");
    source
        .lines()
        .filter_map(|line| {
            let rest = &line[line.find(&needle)? + needle.len()..];
            let comma = rest.find(',')?;
            let identifier = rest[..comma].trim().to_string();
            let rest = &rest[comma + 1..];
            let rest = &rest[rest.find('"')? + 1..];
            Some((identifier, rest[..rest.find('"')?].to_string()))
        })
        .collect()
}

// Add narrow extension points to the pinned modules in OUT_DIR only.
// Stop on upstream drift instead of silently applying a partial adapter.
fn hook(source: &mut String, before: &str, after: &str) {
    assert_eq!(
        source.matches(before).count(),
        1,
        "review SDK hook: {before}"
    );
    *source = source.replacen(before, after, 1);
}

fn adapted(name: &str) -> String {
    let path = format!("../build/sdk/apps/open/ladybird/src/{name}.rs");
    println!("cargo:rerun-if-changed={path}");
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .skip_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    net_adapter::build(&manifest, &out_dir, adapted("net"));
    media_adapter::build(&manifest, &out_dir);

    // Scripting changes how the HTML parser tokenizes <noscript> even
    // before any code runs. The Rust adapter still never executes a script.
    let mut dom = adapted("dom");
    hook(
        &mut dom,
        "pub fn parse(html: &str) -> Document {",
        "pub fn parse(html: &str) -> Document { parse_with_scripting(html, false) }
         pub fn parse_with_scripting(html: &str, scripting: bool) -> Document {",
    );
    hook(
        &mut dom,
        "rust_html_parser_run_document(parser, tokenizer, host, false, true, false)",
        "rust_html_parser_run_document(parser, tokenizer, host, scripting, true, false)",
    );
    fs::write(out_dir.join("dom.rs"), dom).unwrap();
    let mut css = adapted("style");
    hook(
        &mut css,
        "VIEWPORT_CSS_HEIGHT: f32 = 738.0",
        "VIEWPORT_CSS_HEIGHT: f32 = 684.0",
    );
    hook(
        &mut css,
        "fn media_branch_applies(",
        "fn stock_media_branch(",
    );
    hook(&mut css, "fn length(v:", "fn stock_length(v:");
    hook(
        &mut css,
        "if s.out_of_flow && (s.visibility_hidden || s.offscreen) {",
        "if s.out_of_flow && s.offscreen {",
    );
    hook(
        &mut css,
        "if let Some(px) = length(first, em, VIEWPORT_CSS_WIDTH * SCALE)\n                && px <= -500.0 * SCALE\n            {\n                s.offscreen = true;",
        "if let Some(px) = length(value, em, VIEWPORT_CSS_WIDTH * SCALE) {
                if px <= -0.5 * VIEWPORT_CSS_WIDTH * SCALE {
                    s.offscreen = true;
                }",
    );
    hook(
        &mut css,
        "s.font_size = s.font_size.max(10.0 * SCALE);",
        "s.font_size = s.font_size.clamp(10.0 * SCALE, 48.0 * SCALE);",
    );
    hook(
        &mut css,
        "pub visibility_hidden: bool,",
        "pub visibility_hidden: bool, pub content_hidden: bool,",
    );
    hook(
        &mut css,
        "visibility_hidden: false,",
        "visibility_hidden: false, content_hidden: false,",
    );
    hook(
        &mut css,
        "visibility_hidden: self.visibility_hidden,",
        "visibility_hidden: self.visibility_hidden, content_hidden: false,",
    );
    hook(
        &mut css,
        r#""visibility" => {"#,
        r#""content-visibility" => s.content_hidden = first.eq_ignore_ascii_case("hidden"),
        "visibility" => {"#,
    );
    hook(
        &mut css,
        "if s.opacity <= 0.01 {\n                    s.visually_hidden = true;\n                }",
        "",
    );
    hook(
        &mut css,
        "if s.visually_hidden {",
        "if s.visually_hidden || s.content_hidden || s.opacity == 0.0 {",
    );
    adapt::styles(&mut css);
    fs::write(out_dir.join("style.rs"), css).unwrap();

    let mut layout = adapted("layout");
    // Keep the alt-only path for stock callers without a vector decoder.
    hook(
        &mut layout,
        "struct Builder<'a> {",
        "struct Builder<'a> { vectors: bool,",
    );
    hook(
        &mut layout,
        "let mut b = Builder {",
        "let mut b = Builder { vectors,",
    );
    hook(&mut layout, "let has_block = compute_has_block(d, styles);", "
        layout_with_vectors(d, styles, fonts, width, false)
    }
    pub fn layout_with_vectors(d: &Document, styles: &[Style], fonts: &Fonts, width: i32, vectors: bool) -> Layout {
        let has_block = compute_has_block(d, styles);");
    let begin = layout.find("    fn image_size(").unwrap();
    let end = layout.find("    fn emit_image_slot(").unwrap();
    layout.replace_range(
        begin..end,
        "    fn image_size(&self, node: usize, max_w: i32) -> Option<(i32,i32)> {
        let s=&self.styles[node];
        let (w,h)=crate::mobile::image_size(self.d, node, s, max_w, self.vectors)?;
        if s.extra.as_ref().is_some_and(|e|e.cover) && matches!(s.height,Dim::Percent(_))
            && let Some(parent)=self.container && parent.height()>0
            && let Some(height)=s.height.resolve(parent.height() as f32) {
            return Some((w,height.clamp(1.,1368.) as i32));
        }
        Some((w,h))
    }\n",
    );
    adapt::layout(&mut layout);
    fs::write(out_dir.join("layout.rs"), layout).unwrap();
    // The pinned Reader exports flattened text only. Include it in the
    // selection adapter's scope so its article and clutter heuristics remain
    // the single source of truth. include! cannot accept inner doc comments.
    let reader = manifest.join("../build/sdk/apps/open/ladybird/src/reader.rs");
    println!("cargo:rerun-if-changed={}", reader.display());
    let source = fs::read_to_string(reader).unwrap();
    let body = source
        .lines()
        .skip_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(out_dir.join("reader.rs"), body).unwrap();
    let web = manifest.join("../build/sdk/build/ladybird/Libraries/LibWeb");
    let pointer = env::var("CARGO_CFG_TARGET_POINTER_WIDTH")
        .unwrap()
        .parse::<usize>()
        .unwrap()
        / 8;
    let lists = [
        ("HTML/TagNames.h", "__ENUMERATE_HTML_TAG", "html_tag"),
        (
            "HTML/AttributeNames.h",
            "__ENUMERATE_HTML_ATTRIBUTE",
            "html_attribute",
        ),
        ("SVG/TagNames.h", "__ENUMERATE_SVG_TAG", "svg_tag"),
        ("MathML/TagNames.h", "__ENUMERATE_MATHML_TAG", "mathml_tag"),
    ];
    let mut statics = String::new();
    let mut register =
        String::from("pub fn register(intern: &mut dyn FnMut(&str) -> usize) {\n    unsafe {\n");
    for (header, macro_name, prefix) in lists {
        let path = web.join(header);
        println!("cargo:rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e} (run tools/prepare.py)", path.display()));
        for (identifier, name) in names(&text, macro_name) {
            if name.len() < pointer && name.is_ascii() {
                continue;
            }
            let symbol = format!("ladybird_{prefix}_name_{identifier}");
            writeln!(
                statics,
                "#[unsafe(no_mangle)]\npub static mut {symbol}: usize = 0;"
            )
            .unwrap();
            writeln!(register, "        {symbol} = intern({name:?});").unwrap();
        }
    }
    register.push_str("    }\n}\n");
    let out = out_dir.join("names.rs");
    fs::write(
        out,
        format!("// Generated by build.rs.\n{statics}\n{register}"),
    )
    .unwrap();
    let head = manifest.join("../build/sdk/build/ladybird/.git/HEAD");
    println!("cargo:rerun-if-changed={}", head.display());
    let commit = fs::read_to_string(&head).unwrap_or_default();
    println!(
        "cargo:rustc-env=LADYBIRD_COMMIT={}",
        commit.trim().get(..12).unwrap_or("unknown")
    );
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=adapt.rs");
}
