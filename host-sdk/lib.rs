//! The platform-independent parts of the real SDK, without Linux devices.
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/canvas.rs"]
pub mod canvas;
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/emoji.rs"]
pub mod emoji;
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/http.rs"]
pub mod http;
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/text.rs"]
pub mod text;
#[rustfmt::skip]
#[path = "../build/sdk/apps/lib/violet/src/store.rs"]
pub mod store;
pub use canvas::{Canvas, Color, Rect, mix, rgb};
pub use text::{Face, Fonts};
pub const W: usize = 720;
pub const H: usize = 1600;
pub mod frame {
    pub fn start_mark(_: &str) {}
}
