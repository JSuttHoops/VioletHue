//! Render a local fixture with the real portable layout and paint paths.
use engine::{
    layout::{self, Item},
    violet::{Canvas, Rect},
};
use std::{
    env, fs,
    io::{self, Write},
    time::Instant,
};
fn main() {
    let file = env::args().nth(1).expect("HTML fixture");
    let html = fs::read_to_string(file).unwrap();
    let start = Instant::now();
    let (page, fonts) = violethue::web::fixture_layout(&html);
    let mut canvas = Canvas::new(720, 1368);
    canvas.fill(Rect::new(0, 0, 720, 1368), page.background);
    let pictures = violethue::web::fixture_pictures(&page);
    layout::paint_page(
        &mut canvas,
        &fonts,
        &page,
        |key| {
            pictures
                .get(key)
                .map(|p| (p.width, p.height, p.pixels.as_slice()))
        },
        None,
        0,
        0,
        1368,
    );
    let micros = start.elapsed().as_micros();
    let mut marks = 0;
    let mut text = Vec::new();
    for item in &page.items {
        match item {
            Item::Dot { .. } => marks += 1,
            Item::Text {
                x,
                baseline,
                size,
                bold,
                text: label,
                ..
            } if !label.trim().is_empty() => {
                let f = if *bold {
                    fonts.bold(*size)
                } else {
                    fonts.regular(*size)
                };
                text.push((
                    *x,
                    *baseline - f.ascent(),
                    *x + f.width(label),
                    *baseline,
                    label,
                ));
            }
            _ => (),
        }
    }
    let decoded = page
        .images
        .iter()
        .filter(|i| pictures.contains_key(&i.src))
        .count();
    let boxes: Vec<_> = page
        .images
        .iter()
        .map(|img| {
            let r = img.rect;
            (r.x0, r.y0, r.x1, r.y1)
        })
        .collect();
    let metrics = serde_json::json!({
        "micros":micros,"height":page.height,"bullets":marks,"text":text,
        "images":page.images.len(),"image_boxes":boxes,"decoded":decoded,"items":page.items.len()
    });
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "{metrics}").unwrap();
    for px in &canvas.px[..] {
        out.write_all(&px.to_be_bytes()[1..]).unwrap();
    }
}
