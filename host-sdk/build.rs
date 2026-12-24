use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(violet_guest)");
    if env::var("TARGET").unwrap() == "aarch64-unknown-linux-musl" {
        println!("cargo:rustc-cfg=violet_guest");
    }
    // Fonts' fields are private. Include the SDK text module alongside the
    // extra constructor, rebasing its embedded assets from OUT_DIR. No SDK edits.
    let src = "../build/sdk/apps/lib/violet/src/text.rs";
    println!("cargo:rerun-if-changed={src}");
    let text = fs::read_to_string(src).unwrap();
    let text = text.replacen("//!", "//", 1).replace(
        r#""../fonts/""#,
        r#"env!("CARGO_MANIFEST_DIR"), "/../build/sdk/apps/lib/violet/fonts/""#,
    );
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("text.rs"),
        text,
    )
    .unwrap();
}
