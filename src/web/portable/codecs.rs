//! Extra image formats for the normal two-at-a-time image worker.
use engine::image::{self, DecodedImage};
use resvg::{tiny_skia, usvg};
use std::io::Cursor;

pub(super) const INLINE: &str = "data:image/svg+xml,";
const VECTOR_BYTES: usize = 96 * 1024;

pub(super) fn inline(source: &str, width: u32) -> Option<DecodedImage> {
    use base64::Engine;
    if source.len() > VECTOR_BYTES * 3 + 40 {
        return None;
    }
    if let Some(raw) = source.strip_prefix("data:image/svg+xml;utf8,") {
        let xml = percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .ok()?;
        return svg(&xml, width);
    }
    if let Some(raw) = source.strip_prefix(INLINE) {
        if raw.trim_start().starts_with('<') {
            return svg(raw, width);
        }
        let xml = percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .ok()?;
        return svg(&xml, width);
    }
    let raw = source.strip_prefix("data:image/svg+xml;base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(raw).ok()?;
    svg(std::str::from_utf8(&bytes).ok()?, width)
}

pub(super) fn decode(data: &[u8], width: u32) -> Option<DecodedImage> {
    if data.len() > image::MAX_INPUT_BYTES {
        return None;
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        return webp(data, width);
    }
    if data.len() <= VECTOR_BYTES
        && let Ok(xml) = std::str::from_utf8(data)
        && xml
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
    {
        return svg(xml, width);
    }
    image::decode(data, width)
}

fn webp(data: &[u8], width: u32) -> Option<DecodedImage> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(data)).ok()?;
    decoder.set_memory_limit(image::MAX_INPUT_BYTES);
    let (w, h) = decoder.dimensions();
    // Limit transient RGBA output to 8 MiB. Avoid an animation canvas and
    // never allocate a second full-size ARGB copy when scaling photographs.
    if w == 0
        || h == 0
        || w.max(h) > image::MAX_IMAGE_DIM
        || u64::from(w) * u64::from(h) > 2_097_152
        || decoder.is_animated()
    {
        return None;
    }
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let mut raw = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut raw).ok()?;
    let width = w.min(width.clamp(1, image::MAX_DISPLAY_WIDTH));
    let height = ((h * width + w / 2) / w).max(1);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in 0..height {
        let y = (2 * row + 1) * h / (2 * height);
        for col in 0..width {
            let x = (2 * col + 1) * w / (2 * width);
            let offset = (y * w + x) as usize * channels;
            let pixel = &raw[offset..offset + channels];
            pixels.push(u32::from_be_bytes([
                pixel.get(3).copied().unwrap_or(255),
                pixel[0],
                pixel[1],
                pixel[2],
            ]));
        }
    }
    Some(DecodedImage {
        width,
        height,
        pixels,
    })
}

/// Render static vector artwork only. No resources, font database, filters,
/// use trees, patterns, animation or scripts. Inspect depth before usvg walks it.
pub(super) fn svg(xml: &str, width: u32) -> Option<DecodedImage> {
    if xml.len() > VECTOR_BYTES || !xml.contains("<svg") {
        return None;
    }
    let doc = usvg::roxmltree::Document::parse_with_options(
        xml,
        usvg::roxmltree::ParsingOptions {
            nodes_limit: 1200,
            allow_dtd: false,
            ..Default::default()
        },
    )
    .ok()?;
    if doc.root_element().tag_name().name() != "svg" {
        return None;
    }
    for node in doc.descendants().filter(|n| n.is_element()) {
        if node.ancestors().nth(24).is_some()
            || !matches!(
                node.tag_name().name(),
                "svg"
                    | "path"
                    | "rect"
                    | "circle"
                    | "ellipse"
                    | "line"
                    | "polyline"
                    | "polygon"
                    | "g"
                    | "defs"
                    | "linearGradient"
                    | "radialGradient"
                    | "stop"
                    | "title"
                    | "desc"
                    | "clipPath"
                    | "style"
                    | "metadata"
            )
            || node
                .attributes()
                .any(|a| a.name() == "href" || a.name().starts_with("on"))
        {
            return None;
        }
    }
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_xmltree(&doc, &options).ok()?;
    if tree.root().children().is_empty() {
        return None;
    }
    let size = tree.size();
    let scale =
        (width.clamp(1, image::MAX_DISPLAY_WIDTH) as f32 / size.width()).min(900. / size.height());
    let width = (size.width() * scale).round().clamp(1., 720.) as u32;
    let height = (size.height() * scale).round().clamp(1., 900.) as u32;
    let mut target = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut target.as_mut(),
    );
    let pixels = target
        .pixels()
        .iter()
        .map(|p| {
            let p = p.demultiply();
            u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])
        })
        .collect();
    Some(DecodedImage {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webp_by_signature_with_alpha_and_scaling() {
        use image_webp::{ColorType, WebPEncoder};
        let mut data = Vec::new();
        WebPEncoder::new(&mut data)
            .encode(&[255, 0, 0, 255, 0, 255, 0, 120], 2, 1, ColorType::Rgba8)
            .unwrap();
        let result = decode(&data, 720).unwrap();
        assert_eq!(result.pixels, [0xffff0000, 0x7800ff00]);
        assert_eq!(decode(&data, 1).unwrap().pixels.len(), 1);
        assert!(decode(&data[..14], 720).is_none());
        assert!(decode(&vec![0; image::MAX_INPUT_BYTES + 1], 720).is_none());
    }
    #[test]
    fn bounded_alpha_svg_and_no_external_resources() {
        let vector = |content: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10">{content}</svg>"#
            )
        };
        let shape = vector(r#"<path fill="red" d="M0 0H10V10H0Z"/>"#);
        let image = decode(shape.as_bytes(), 80).unwrap();
        assert_eq!((image.width, image.height), (80, 40));
        assert_eq!(image.pixels[5], 0xffff0000);
        assert_eq!(image.pixels[70], 0);
        for content in [
            r#"<image href="https://example.org/a"/>"#,
            "<script/>",
            "<use/>",
            "<filter/>",
        ] {
            assert!(svg(&vector(content), 20).is_none());
        }
        assert!(svg(&vector(&"<g>".repeat(30)), 20).is_none());
    }
}
