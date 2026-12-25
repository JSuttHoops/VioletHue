use super::{adapted, hook};
use std::{env, fs, path::Path};

pub fn build(manifest: &Path, out: &Path) {
    println!("cargo:rustc-check-cfg=cfg(ladybird_video)");
    if env::var_os("CARGO_FEATURE_MEDIA").is_none() {
        return;
    }
    let mut source = adapted("video");
    hook(
        &mut source,
        "pub fn start(source: VideoSource) -> Self {",
        "pub fn start(source: VideoSource, policy: crate::shield::Protection) -> Self {\n        let _ = policy;",
    );
    hook(
        &mut source,
        "ffmpeg_impl::run_session(\n                    source,",
        "ffmpeg_impl::run_session(\n                    source, policy,",
    );
    hook(
        &mut source,
        "pub fn run_session(\n        source: VideoSource,",
        "pub fn run_session(\n        source: VideoSource, policy: crate::shield::Protection,",
    );
    hook(
        &mut source,
        "struct NetRangeFetcher {",
        "struct NetRangeFetcher {\n        policy: crate::shield::Protection,",
    );
    hook(
        &mut source,
        "NetRangeFetcher { url: stream_url, ua }",
        "NetRangeFetcher { url: stream_url, ua, policy }",
    );
    hook(
        &mut source,
        "net::fetch_range(&self.url,",
        "net::filtered_range(self.policy, &self.url,",
    );
    hook(
        &mut source,
        "if kind == 2 && !ptr.is_null()",
        r#"if kind == -2 {
                meta.lock().unwrap().error=Some("Unsupported video or audio format".to_owned());
                break;
            }
            if kind == 2 && !ptr.is_null()"#,
    );
    fs::write(out.join("video.rs"), source).unwrap();
    if env::var("TARGET").unwrap() != "aarch64-unknown-linux-musl" {
        return;
    }
    let libs = manifest.join("../build/media");
    println!("cargo:rustc-cfg=ladybird_video");
    println!("cargo:rustc-link-search=native={}", libs.display());
    for lib in ["ffshim", "avformat", "avcodec", "swresample", "avutil"] {
        let path = libs.join(format!("lib{lib}.a"));
        assert!(
            path.is_file(),
            "Run python tools/media.py before the ARM64 media build"
        );
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rustc-link-lib=static={lib}");
    }
}

pub fn network(s: &mut String) {
    hook(
        s,
        "pub fn fetch_range(",
        r#"pub fn fetch_range(url: &Url, ua: &str, start: u64, end: u64) -> io::Result<(Vec<u8>,Option<u64>)> {
    filtered_range(Protection::default(),url,ua,start,end)
}
pub fn filtered_range(policy: Protection,"#,
    );
    hook(
        s,
        "let mut url = start_url.clone();",
        r#"if policy.skip_resource(start_url, ResourceKind::Image) {
        return Err(shield::denied());
    }
    let mut url = start_url.clone();"#,
    );
    hook(
        s,
        "validate_redirect(&url, location, started_private, ResourceKind::Image)?;",
        r#"checked_redirect(policy, &url, location, started_private, ResourceKind::Image)?;
            if url.https && !next.https {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "unsafe media redirect"));
            }"#,
    );
}
