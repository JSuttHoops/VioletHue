fn main() {
    println!("cargo:rustc-check-cfg=cfg(violet_guest)");
    if std::env::var("TARGET").unwrap() == "aarch64-unknown-linux-musl" {
        println!("cargo:rustc-cfg=violet_guest");
    }
}
