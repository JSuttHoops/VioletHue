use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn pack_font(out: &Path, root: &str, name: &str) {
    let src = Path::new(root).join(name);
    println!("cargo:rerun-if-changed={}", src.display());
    let original = fs::read(&src).unwrap();
    let packed = miniz_oxide::deflate::compress_to_vec(&original, 9);
    let decoded =
        miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, original.len()).unwrap();
    assert!(decoded == original, "font round trip failed for {name}");
    let dest = out.join(format!("{name}.deflate"));
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    fs::write(dest, packed).unwrap();
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(violet_guest)");
    if env::var("TARGET").unwrap() == "aarch64-unknown-linux-musl" {
        println!("cargo:rustc-cfg=violet_guest");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in [
        "Go-Regular.ttf",
        "Go-Medium.ttf",
        "Go-Bold.ttf",
        "faceplate/Inter-Regular.ttf",
        "faceplate/Inter-Medium.ttf",
    ] {
        pack_font(&out, "../build/sdk/apps/lib/violet/fonts", name);
    }
    for name in ["SourceSerif4-Regular.ttf", "SourceSerif4-Semibold.ttf"] {
        pack_font(&out, "../fonts", name);
    }

    // The SDK's private family_file! macro owns both the on-device file
    // path and the embedded fallback. Only adapt the latter in OUT_DIR.
    let src = "../build/sdk/apps/lib/violet/src/text.rs";
    println!("cargo:rerun-if-changed={src}");
    let text = fs::read_to_string(src).unwrap();
    let embedded =
        r#"std::borrow::Cow::Borrowed(&include_bytes!(concat!("../fonts/", $name))[..])"#;
    assert_eq!(text.matches(embedded).count(), 1, "SDK font loader changed");
    let text = text
        .replacen("//!", "//", 1)
        .replace(embedded, "packed_font!($name)");
    fs::write(out.join("text.rs"), text).unwrap();
}
