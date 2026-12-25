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
    adapt_playback(&mut source);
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

fn adapt_playback(s: &mut String) {
    hook(s, "gen_id: u32,", "gen_id: u32, due: Instant,");
    hook(
        s,
        "AudioPacket { gen_id: cur_gen,",
        "AudioPacket { gen_id: cur_gen, due: crate::av_clock::due(&mut clock_anchor, pts_ms, Instant::now()),",
    );
    // Keep Ladybird's device lifetime and bounded channel. Replace the unpaced
    // write loop, including its wait on pause, so old packets never resume.
    let start = s.find("if pkt.gen_id != a_gen.load(Relaxed)").unwrap();
    let end = s
        .find("            }\n            // Explicit drop closes")
        .unwrap();
    let writer = s[start..end].to_owned();
    hook(
        s,
        &writer,
        r#"if let Some(ref mut f) = dev {
                    let cancelled = || a_stop.load(Relaxed) || a_paused.load(Relaxed)
                        || pkt.gen_id != a_gen.load(Relaxed);
                    if crate::av_clock::play(f, &pkt.pcm, pkt.due, cancelled).is_err() {
                        dev = None;
                    }
                }
"#,
    );
    // Snapshot the generation before decoding. Even a pause and resume between
    // decoder iterations must invalidate old audio without muting new packets.
    hook(s, "let mut cur_gen = audio_gen.load(Relaxed);", "");
    hook(
        s,
        "let req_seek = seek_target_ms.swap",
        "let cur_gen = audio_gen.load(Relaxed);\n            let req_seek = seek_target_ms.swap",
    );
    let refresh = "                cur_gen = audio_gen.load(Relaxed);\n";
    assert_eq!(s.matches(refresh).count(), 2, "review SDK audio generation");
    *s = s.replace(refresh, "");
    hook(s, "use std::io::Write;", "");
    hook(
        s,
        "let kind = unsafe { ff_next_ex",
        "let read_started = Instant::now();\n            let kind = unsafe { ff_next_ex",
    );
    hook(
        s,
        "buffered_ms.store(reader.buffered_fraction_ms(total_dur_ms), Relaxed);",
        r#"let buffered = reader.buffered_fraction_ms(total_dur_ms);
            if buffered_ms.load(Relaxed) != buffered {
                crate::av_clock::after_refill(&mut clock_anchor, read_started.elapsed());
                buffered_ms.store(buffered, Relaxed);
            }"#,
    );
    // Decode keyframe preroll cheaply, but don't present it or start the clock.
    hook(
        s,
        "let mut seek_floor_ms: i64 = -1;",
        "let mut seek_floor_ms: i64 = -1;\n        let mut preroll = false;",
    );
    hook(
        s,
        "if ret >= 0 {\n                    seek_floor_ms = req_seek;",
        "preroll = ret >= 0 && req_seek > 0;\n                seek_floor_ms = if ret >= 0 { req_seek } else { -1 };\n                if ret >= 0 {",
    );
    hook(
        s,
        "if seek_floor_ms >= 0 { 1 } else { 0 }",
        "i32::from(preroll)",
    );
    hook(s, "pts_ms + 40 < seek_floor_ms", "pts_ms < seek_floor_ms");
    hook(s, "pts_ms + 60 < seek_floor_ms", "pts_ms < seek_floor_ms");
    hook(
        s,
        "if seek_floor_ms >= 0 {\n                    seek_floor_ms = -1;\n                    clock_anchor = Some((Instant::now(), pts_ms));",
        "if seek_floor_ms >= 0 {\n                    seek_floor_ms = -1;",
    );
    hook(
        s,
        "pts_ms + 120 >= seek_floor_ms {\n                    seek_floor_ms = -1;\n                    clock_anchor = Some((Instant::now(), pts_ms));",
        "pts_ms.saturating_add(120) >= seek_floor_ms {\n                    preroll = false;",
    );
    hook(
        s,
        "if stop.load(Relaxed) || seek_target_ms.load(Relaxed) >= 0 {\n                    continue;",
        "if stop.load(Relaxed) || seek_target_ms.load(Relaxed) >= 0 || (paused.load(Relaxed) && !preview_one_frame) {\n                    continue;",
    );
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
        r#"checked_redirect(policy, &[], &url, location, started_private, ResourceKind::Image)?;
            if url.https && !next.https {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "unsafe media redirect"));
            }"#,
    );
}
