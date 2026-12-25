//! One text implementation on host and handset. Keep native devices and
//! the exact native canvas type on ARM so presentation needs no conversion.
#[cfg(violet_guest)]
pub use native::{
    PinchEvent, canvas, device, enable_multitouch, faceplate::look, frame, home, http, log, store,
    sys,
};
#[cfg(not(violet_guest))]
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/canvas.rs"]
pub mod canvas;
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/emoji.rs"]
pub mod emoji;
#[cfg(not(violet_guest))]
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/http.rs"]
pub mod http;
pub mod text {
    // family_named loads each face on first use. The decoded bytes can
    // be released as soon as fontdue has parsed the original outlines.
    macro_rules! packed_font {
        ($name:literal) => {{
            let packed = include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".deflate"));
            std::borrow::Cow::Owned(
                miniz_oxide::inflate::decompress_to_vec(packed).expect("embedded font"),
            )
        }};
    }

    include!(concat!(env!("OUT_DIR"), "/text.rs"));

    impl Fonts {
        pub fn source_serif() -> Self {
            let regular = family_named("SourceSerif4-Regular", || {
                packed_font!("SourceSerif4-Regular.ttf")
            });
            let bold = family_named("SourceSerif4-Semibold", || {
                packed_font!("SourceSerif4-Semibold.ttf")
            });
            Self {
                regular,
                medium: bold.clone(),
                bold,
            }
        }
    }
}
#[cfg(not(violet_guest))]
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/store.rs"]
pub mod store;
pub use canvas::{Canvas, Color, Rect, mix, rgb};
pub use text::{Face, Fonts};
pub const W: usize = 720;
pub const H: usize = 1600;
#[cfg(not(violet_guest))]
pub mod frame {
    pub fn start_mark(_: &str) {}
}
