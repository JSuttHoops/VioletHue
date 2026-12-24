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
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/dom.rs"]
pub mod dom;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/hydrate.rs"]
pub mod hydrate;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/image.rs"]
pub mod image;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/layout.rs"]
pub mod layout;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/net.rs"]
pub mod net;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/reader.rs"]
pub mod reader;
#[rustfmt::skip]
#[path = "../build/sdk/apps/open/ladybird/src/style.rs"]
pub mod style;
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
