//! Narrow, checked changes to the pinned SDK network module in OUT_DIR.
//! Keep transport, local-network defenses, cancellation and size bounds upstream.
use super::{hook, rule_key::*};
use std::{collections::BTreeMap, fs, path::Path};

fn compile_index(sdk: &Path, out: &Path) {
    let mut hosts = BTreeMap::<String, u64>::new();
    println!("cargo:rerun-if-changed=filters.txt");
    for line in include_str!("filters.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (kind, host) = line.split_once(' ').expect("invalid filter record");
        let flags = match kind {
            "a" => ADS | DOCUMENT,
            "d" => DOCUMENT,
            "t" => TRACKERS,
            _ => panic!("unknown filter category"),
        };
        *hosts.entry(host.to_owned()).or_default() |= flags;
    }

    // Preserve the SDK's existing coverage, split by purpose. Do not
    // make general-purpose services strict navigation blocks.
    let path = sdk.join("privacy.rs");
    println!("cargo:rerun-if-changed={}", path.display());
    let privacy = fs::read_to_string(path).unwrap();
    let stock = privacy
        .split_once("const TRACKER_DOMAINS: &[&str] = &[")
        .unwrap()
        .1
        .split_once("];")
        .unwrap()
        .0;
    let mut network = false;
    for l in stock.lines().map(str::trim) {
        if l.starts_with("//") {
            network = l.contains("Major ad networks");
        }
        if let Some(domain) = l.strip_prefix('"').and_then(|l| l.strip_suffix("\",")) {
            let flag = if network
                || matches!(
                    domain,
                    "doubleclick.net"
                        | "googleadservices.com"
                        | "googlesyndication.com"
                        | "googletagservices.com"
                        | "adservice.google.com"
                        | "adsense.google.com"
                        | "2mdn.net"
                        | "ads-twitter.com"
                        | "static.ads-twitter.com"
                        | "an.facebook.com"
                ) {
                ADS
            } else {
                TRACKERS
            };
            let entry = hosts.entry(domain.to_owned()).or_default();
            if *entry & (ADS | TRACKERS) == 0 {
                *entry |= flag;
            }
        }
    }
    // Dedicated click-through and distribution hosts. Avoid blocking the
    // marketing home pages of analytics vendors when browsing directly.
    for domain in [
        "doubleclick.net",
        "googleadservices.com",
        "googlesyndication.com",
        "adservice.google.com",
        "adnxs.com",
        "adsrvr.org",
        "serving-sys.com",
        "trc.taboola.com",
        "paid.outbrain.com",
        "adclick.g.doubleclick.net",
        "clickadu.com",
        "popads.net",
        "popcash.net",
    ] {
        *hosts.entry(domain.to_owned()).or_default() |= ADS | DOCUMENT;
    }
    // Generate both representations from the same merged SDK and EasyList set.
    // Only Full references the text file, so the compact ELF keeps just hashes.
    let mut domains = String::new();
    for (domain, flags) in &hosts {
        domains.push(char::from(b'0' + *flags as u8));
        domains.push_str(domain);
        domains.push('\n');
    }
    fs::write(out.join("shield-domains.txt"), domains).unwrap();
    let mut rows: Vec<_> = hosts
        .iter()
        .map(|(domain, flags)| {
            assert!(domain.is_ascii() && domain.contains('.') && domain.len() <= 253);
            (domain.bytes().rev().fold(START, extend) & !FLAGS) | flags
        })
        .collect();
    rows.sort_unstable();
    assert!(
        rows.windows(2).all(|p| p[0] & !FLAGS != p[1] & !FLAGS),
        "filter fingerprint collision"
    );
    let bytes: Vec<_> = rows.into_iter().flat_map(u64::to_le_bytes).collect();
    fs::write(out.join("shield.bin"), bytes).unwrap();
}

pub fn build(manifest: &Path, out: &Path, source: String) {
    println!("cargo:rerun-if-changed=net_adapter.rs");
    println!("cargo:rerun-if-changed=rule_key.rs");
    let sdk = manifest.join("../build/sdk/apps/open/ladybird/src");
    compile_index(&sdk, out);
    let mut net = source[source.find("#[path = \"cache.rs\"]").unwrap()..].to_owned();
    for name in ["privacy.rs", "cache.rs"] {
        hook(
            &mut net,
            &format!("#[path = {name:?}]"),
            &format!("#[path = {:?}]", sdk.join(name)),
        );
    }
    hook(
        &mut net,
        "use crate::url::{self, Url};",
        "use crate::url::{self, Url};\nuse crate::shield::{self, Protection};",
    );
    // Keep original entry points for stock callers and tests. VioletHue passes
    // the immutable per-job policy explicitly, even to nested parallel workers.
    hook(
        &mut net,
        "fn load_inner(",
        r#"pub fn load_inner(policy: Protection, start:&Url, kind:ResourceKind, use_cache:bool, referer_origin:Option<&Url>, cancel:Option<&Arc<AtomicU64>>, generation:u64) -> io::Result<LoadedPage> {
    load_for_sites(&[],policy,start,kind,use_cache,referer_origin,cancel,generation)
}
pub fn load_for_sites(allowed:&[String],policy: Protection,"#,
    );
    for cache in ["true", "false"] {
        hook(
            &mut net,
            &format!("load_inner(start, kind, {cache}"),
            &format!("load_inner(Protection::default(), start, kind, {cache}"),
        );
    }
    hook(
        &mut net,
        "load_inner(target, kind,",
        "load_inner(policy, target, kind,",
    );
    hook(
        &mut net,
        "fn exchange_with_redirects(",
        "fn exchange_with_redirects(policy: Protection, allowed:&[String],",
    );
    for (method, policy) in [
        ("GET", "policy,allowed"),
        ("POST", "Protection::default(),&[]"),
    ] {
        hook(
            &mut net,
            &format!("exchange_with_redirects(\n        start,\n        \"{method}\""),
            &format!("exchange_with_redirects({policy},\n        start,\n        \"{method}\""),
        );
    }
    hook(
        &mut net,
        "fn validate_redirect(",
        r#"fn validate_redirect(current: &Url, location: &str, private: bool, kind: ResourceKind) -> io::Result<(Url, usize, bool)> {
    checked_redirect(Protection::default(), &[], current, location, private, kind)
}
fn checked_redirect(policy: Protection, allowed:&[String],"#,
    );
    hook(
        &mut net,
        "validate_redirect(&url, location, started_private, kind)?",
        "checked_redirect(policy, allowed, &url, location, started_private, kind)?",
    );
    hook(
        &mut net,
        "pub fn fetch_subresources(",
        r#"pub fn fetch_subresources(urls: &[Url], kind: ResourceKind, page: Option<&Url>, cancel: Option<&Arc<AtomicU64>>, generation: u64) -> SubresourceBatch {
    fetch_filtered(Protection::default(), urls, kind, page, cancel, generation)
}
pub fn fetch_filtered(policy: Protection,"#,
    );

    hook(
        &mut net,
        "kind.is_subresource() && privacy::is_blocked_subresource(start)",
        "policy.for_host(start.host(),allowed).blocks(start, kind)",
    );
    hook(
        &mut net,
        "kind.is_subresource() && privacy::is_blocked_subresource(&next)",
        "policy.for_host(next.host(),allowed).blocks(&next, kind)",
    );
    hook(
        &mut net,
        "if privacy::is_blocked_subresource(u)",
        "if policy.blocks(u, kind)",
    );
    for (label, var) in [("subresource", "start"), ("redirect to", "next")] {
        hook(
            &mut net,
            &format!(
                "return Err(io::Error::new(\n            io::ErrorKind::PermissionDenied,\n            format!(\"blocked tracker {label} {{}}\", {var}.host()),\n        ));"
            ),
            "return Err(shield::denied());",
        );
    }
    hook(
        &mut net,
        "initial_method == \"GET\" && !kind.is_subresource()",
        "policy.for_host(start.host(),allowed).clean() && initial_method == \"GET\" && !kind.is_subresource()",
    );
    hook(
        &mut net,
        "if !kind.is_subresource() {\n        let (cleaned",
        "if policy.for_host(next.host(),allowed).clean() && !kind.is_subresource() {\n        let (cleaned",
    );
    hook(
        &mut net,
        "let cache_key = url.document();",
        "let cache_key = policy.page_cache_key(&url, kind, allowed);",
    );
    hook(
        &mut net,
        "let key = u.document();",
        "let key = policy.cache_key(u, kind);",
    );
    hook(
        &mut net,
        r#"cache::put(cache_key, entry.clone(), ttl);
            let final_key = url.document();
            if final_key != start.document() {
                cache::put(final_key, entry, ttl);
            }"#,
        r#"let final_key = policy.page_cache_key(&url, kind, allowed);
            if final_key != cache_key {
                cache::put(final_key, entry.clone(), ttl);
            }
            cache::put(cache_key, entry, ttl);"#,
    );
    if std::env::var_os("CARGO_FEATURE_MEDIA").is_some() {
        super::media_adapter::network(&mut net);
    }
    fs::write(out.join("net.rs"), net).unwrap();
}
