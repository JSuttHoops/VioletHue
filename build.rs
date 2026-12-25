fn main() {
    println!("cargo:rustc-check-cfg=cfg(violet_guest)");
    if std::env::var("TARGET").unwrap() != "aarch64-unknown-linux-musl" {
        return;
    }
    println!("cargo:rustc-cfg=violet_guest");
    if std::env::var_os("CARGO_FEATURE_FULL").is_none() {
        return;
    }
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=bridge/client.map");
    println!("cargo:rerun-if-changed=build/link");
    println!("cargo:rustc-link-search=native={root}/build/link");
    for flag in [
        &format!("{root}/build/link/Scrt1.o"),
        &format!("{root}/build/link/crti.o"),
        &format!("{root}/build/link/crtn.o"),
        "-pie",
        &format!("--version-script={root}/bridge/client.map"),
        "--dynamic-linker=/lib/ld-musl-aarch64.so.1",
        "-rpath",
        "$ORIGIN/../lib:/apps/violethue/lib",
        "--enable-new-dtags",
        "-z",
        "relro",
        "-z",
        "now",
        "-z",
        "noexecstack",
        "-z",
        "text",
    ] {
        println!("cargo:rustc-link-arg={flag}");
    }
}
