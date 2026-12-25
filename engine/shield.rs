//! One immutable settings snapshot travels with a request, including redirects.
use crate::{net::ResourceKind, rule_key::*, url::Url};
use serde::{Deserialize, Serialize};
use std::{fmt, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Protection {
    pub enabled: bool,
    pub ads: bool,
    pub trackers: bool,
    pub redirects: bool,
    pub clean_links: bool,
    pub cosmetic: bool,
}

impl Default for Protection {
    fn default() -> Self {
        Self {
            enabled: true,
            ads: true,
            trackers: true,
            redirects: true,
            clean_links: true,
            cosmetic: true,
        }
    }
}

const INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shield.bin"));
pub const HOST_COUNT: usize = INDEX.len() / 8;
pub const BLOCK_MESSAGE: &str = "Ad destination blocked";

#[derive(Debug)]
pub struct Blocked;
impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(BLOCK_MESSAGE)
    }
}
impl std::error::Error for Blocked {}
pub(crate) fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, Blocked)
}

// A sorted, read-only table of 61-bit host fingerprints and 3 action bits.
// Build checks reject collisions within the list. No startup parsing or heap index.
fn matches_host(host: &str, mask: u64) -> bool {
    let host = host.trim_end_matches('.');
    if mask == 0 || host.len() > 253 || !host.contains('.') || host.contains(':') {
        return false;
    }
    let records = INDEX.as_chunks::<8>().0;
    let mut hash = START;
    let mut suffix = false;
    for byte in host.bytes().rev().chain([b'.']) {
        if byte == b'.' {
            if suffix {
                let key = hash & !FLAGS;
                if let Ok(i) =
                    records.binary_search_by_key(&key, |b| u64::from_le_bytes(*b) & !FLAGS)
                    && u64::from_le_bytes(records[i]) & mask != 0
                {
                    return true;
                }
            }
            suffix = true;
        }
        hash = extend(hash, byte);
    }
    false
}

impl Protection {
    pub fn for_host(mut self, host: &str, allowed: &[String]) -> Self {
        if allowed
            .binary_search_by(|s| s.as_str().cmp(host.trim_end_matches('.')))
            .is_ok()
        {
            self.enabled = false;
        }
        self
    }

    pub fn append_native_rules(self, out: &mut String) {
        use std::fmt::Write;
        if !self.enabled {
            return;
        }
        let mask = u64::from(self.ads) * ADS | u64::from(self.trackers) * TRACKERS;
        for row in include_str!(concat!(env!("OUT_DIR"), "/shield-domains.txt")).lines() {
            let flags = u64::from(row.as_bytes()[0] - b'0');
            let host = &row[1..];
            if flags & mask != 0 {
                writeln!(out, "||{host}^").unwrap();
            }
            if self.redirects && flags & DOCUMENT != 0 {
                writeln!(out, "||{host}^$document").unwrap();
            }
        }
    }

    pub fn record_native_block(count: usize) {
        crate::net::privacy::record_blocked(count as u64);
    }

    pub(crate) fn blocks(self, url: &Url, kind: ResourceKind) -> bool {
        if !self.enabled {
            return false;
        }
        if matches!(kind, ResourceKind::Html) {
            // Strict blocking applies to dedicated ad destinations, never to
            // arbitrary cross-site hops (sign-in, payment, ordinary redirects).
            return self.redirects && matches_host(url.host(), DOCUMENT);
        }
        let flags = (u64::from(self.ads) * ADS) | (u64::from(self.trackers) * TRACKERS);
        if matches_host(url.host(), flags) {
            return true;
        }
        let path = url.path.split('?').next().unwrap_or("");
        (self.ads
            && [
                "/ads/",
                "/adserver/",
                "/adverts/",
                "/pagead/",
                "/ad_banner/",
            ]
            .iter()
            .any(|prefix| path.starts_with(prefix)))
            || (self.trackers
                && matches!(
                    path,
                    "/tracking/pixel.gif"
                        | "/analytics/collect"
                        | "/tracking.gif"
                        | "/pixel/track.gif"
                ))
    }

    /// Discard blocked candidates before reserving a CSS or image slot.
    /// The transport still checks every request and every redirect.
    pub fn skip_resource(self, url: &Url, kind: ResourceKind) -> bool {
        if self.blocks(url, kind) {
            crate::net::privacy::record_blocked(1);
            return true;
        }
        false
    }

    pub(crate) fn clean(self) -> bool {
        self.enabled && self.clean_links
    }

    // A cached redirect must never jump over a newly enabled rule. Include
    // request kind too, since HTML and images have different filter semantics.
    pub(crate) fn page_cache_key(
        self,
        url: &Url,
        kind: ResourceKind,
        allowed: &[String],
    ) -> String {
        let mut key = self.cache_key(url, kind);
        if !allowed.is_empty() {
            // A server may have redirected through any of the disabled sites.
            // Keep that cache entry private to this exact exception set.
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            allowed.hash(&mut hasher);
            key.push_str(&hasher.finish().to_string());
        }
        key
    }

    pub(crate) fn cache_key(self, url: &Url, kind: ResourceKind) -> String {
        let bits = if self.enabled {
            u8::from(self.ads)
                | u8::from(self.trackers) << 1
                | u8::from(self.redirects) << 2
                | u8::from(self.clean_links) << 3
        } else {
            0
        };
        let mut key = url.document();
        key.push('#');
        key.push(char::from(b'A' + bits));
        key.push(match kind {
            ResourceKind::Html => 'h',
            ResourceKind::Stylesheet => 's',
            ResourceKind::Image => 'i',
        });
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{self, ResourceKind::*};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn domains_obey_dns_boundaries_and_categories() {
        let mut policy = Protection::default();
        let ad = url("https://a.POPADS.NET.:8443/landing");
        let tracker = url("https://pixel.google-analytics.com/collect");
        assert!(policy.blocks(&ad, Html) && policy.blocks(&ad, Image));
        assert!(policy.blocks(&tracker, Stylesheet));
        assert!(!policy.blocks(&tracker, Html));
        for normal in [
            "https://notpopads.net/",
            "https://popads.net.example.org/",
            "https://news.test/advertising?q=popads.net",
            "https://example.org/articles/ads/",
            "https://accounts.google.com/signin",
            "https://example.org/?next=https://doubleclick.net/",
        ] {
            assert!(!policy.blocks(&url(normal), Html));
            assert!(!policy.blocks(&url(normal), Image));
        }
        policy.ads = false;
        assert!(!policy.blocks(&ad, Image));
        assert!(policy.blocks(&ad, Html) && policy.blocks(&tracker, Image));
        policy.redirects = false;
        assert!(!policy.blocks(&ad, Html));
        policy.trackers = false;
        assert!(!policy.blocks(&tracker, Image));
        policy = Protection {
            enabled: false,
            ..Protection::default()
        };
        assert!(!policy.blocks(&ad, Image) && !policy.blocks(&ad, Html));
        assert!(!policy.blocks(&tracker, Image) && !policy.clean());
    }

    #[test]
    fn all_packed_records_are_reachable() {
        let policy = Protection::default();
        for row in include_str!("filters.txt")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let (kind, host) = row.split_once(' ').unwrap();
            let target = url(&format!("https://child.{host}/"));
            // A parent domain or SDK rule can grant additional flags.
            let required = match kind {
                "a" => ADS | DOCUMENT,
                "d" => DOCUMENT,
                "t" => TRACKERS,
                _ => panic!("invalid category"),
            };
            for flag in [ADS, DOCUMENT, TRACKERS] {
                if required & flag != 0 {
                    assert!(matches_host(target.host(), flag), "{host} missing {flag}");
                }
            }
            assert!(
                policy.blocks(&target, if kind == "t" { Image } else { Html }),
                "{host}"
            );
        }
        assert!(
            HOST_COUNT
                >= include_str!("filters.txt")
                    .lines()
                    .filter(|s| s.starts_with("a "))
                    .count()
        );
    }

    // Serve exactly one local response per hop and keep a record of what the
    // socket received. No ad or analytics request is needed for these tests.
    fn server(hops: &[&str]) -> (Url, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let start = url(&format!(
            "http://{}/first?q=ok&utm_source=test",
            listener.local_addr().unwrap()
        ));
        let replies: Vec<_> = hops.iter().map(|target| if target.is_empty() {
            "HTTP/1.1 200 OK\r\nCache-Control: max-age=300\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string()
        } else {
            format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }).collect();
        let task = std::thread::spawn(move || {
            replies
                .into_iter()
                .map(|reply| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut bytes = [0; 2048];
                    let n = stream.read(&mut bytes).unwrap();
                    stream.write_all(reply.as_bytes()).unwrap();
                    String::from_utf8_lossy(&bytes[..n])
                        .lines()
                        .next()
                        .unwrap()
                        .to_owned()
                })
                .collect()
        });
        (start, task)
    }

    #[test]
    fn ad_hop_in_a_redirect_chain_is_a_typed_block() {
        let (start, log) = server(&["/second", "https://ad.doubleclick.net/click"]);
        let err =
            net::load_inner(Protection::default(), &start, Html, false, None, None, 0).unwrap_err();
        assert!(err.get_ref().unwrap().is::<Blocked>());
        assert_eq!(log.join().unwrap().len(), 2);
    }

    #[test]
    fn clean_links_only_changes_document_queries_and_never_the_fragment() {
        for clean_links in [false, true] {
            let policy = Protection {
                clean_links,
                ..Protection::default()
            };
            let (start, log) = server(&["/final?keep=42&fbclid=123#section", ""]);
            let result = net::load_inner(policy, &start, Html, false, None, None, 0).unwrap();
            let requests = log.join().unwrap();
            assert_eq!(requests[0].contains("utm_source"), !clean_links);
            assert_eq!(requests[1].contains("fbclid"), !clean_links);
            assert!(requests[1].contains("keep=42"));
            assert_eq!(result.page.url.fragment.as_deref(), Some("section"));
            assert!(!requests[1].contains('#'));
        }
    }

    #[test]
    fn worker_redirects_and_cache_follow_their_own_policy() {
        // A prior unfiltered request cached this alias. Re-enabling ads must
        // recheck the intermediate hop before loading any of the final bytes.
        let (start, log) = server(&["/ads/mobile.css", "", "/ads/mobile.css"]);
        let off = Protection {
            enabled: false,
            ..Protection::default()
        };
        let fetch =
            |p| net::fetch_filtered(p, std::slice::from_ref(&start), Stylesheet, None, None, 0);
        let first = fetch(off);
        assert!(first.items[0].page.is_some());
        let blocked = fetch(Protection::default());
        assert!(blocked.items[0].blocked && blocked.items[0].page.is_none());
        assert_eq!(blocked.blocked_count, 1);
        let requests = log.join().unwrap();
        assert!(requests[0].contains("utm_source") && requests[2].contains("utm_source"));
        assert_eq!(requests.iter().filter(|s| s.contains("/ads/")).count(), 1);
    }

    #[test]
    fn disabled_blocking_does_not_disable_network_safety() {
        let policy = Protection {
            enabled: false,
            ..Protection::default()
        };
        let batch = net::fetch_filtered(
            policy,
            &[url("http://127.0.0.1/secret")],
            Image,
            Some(&url("https://news.example.org/")),
            None,
            0,
        );
        assert!(batch.items[0].blocked);
        let (start, log) = server(&["javascript:void(0)"]);
        let error = net::load_inner(policy, &start, Html, false, None, None, 0).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(!error.get_ref().unwrap().is::<Blocked>());
        log.join().unwrap();
    }
}
