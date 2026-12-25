//! Exactly one grammar for typed addresses, pins, history, and the origin chip.
use serde::{Deserialize, Serialize};
use url::Url;

pub const LIMIT: usize = 4096;
pub const GUIDE: &str = "violethue://guide";
pub const LOCAL: &[&str] = &[
    "guide",
    "passwords",
    "coast",
    "tides",
    "night",
    #[cfg(feature = "full")]
    "check",
];
pub const ASSET_DIR: &str = "file:///violethue/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    #[serde(alias = "Mojeek", alias = "Google")]
    DuckDuckGo,
    Brave,
    SearXNG,
}
impl Provider {
    pub const ALL: [Self; 3] = [Self::DuckDuckGo, Self::Brave, Self::SearXNG];
    pub fn name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo Lite",
            Self::Brave => "Brave Search",
            Self::SearXNG => "SearXNG",
        }
    }
    pub fn query(self, text: &str, instance: Option<&str>) -> Option<String> {
        let custom;
        let base = match self {
            Self::DuckDuckGo => "https://lite.duckduckgo.com/lite/",
            Self::Brave => "https://search.brave.com/search",
            Self::SearXNG => {
                custom = searx_endpoint(instance?)?;
                &custom
            }
        };
        let url = Url::parse_with_params(base, &[("q", text)]).ok()?;
        (url.as_str().len() <= LIMIT).then(|| url.into())
    }
}

/// Accept an instance root or its search endpoint. Discard any previous
/// search and fragment before persisting a URL copied from a results page.
pub fn searx_endpoint(input: &str) -> Option<String> {
    let input = input.trim();
    if input.chars().any(char::is_whitespace) {
        return None;
    }
    let url = validated(input)?;
    let mut path = url
        .strip_prefix("https://")?
        .split(['?', '#'])
        .next()?
        .trim_end_matches('/')
        .to_string();
    if !path.ends_with("/search") {
        path.push_str("/search");
    }
    let endpoint = format!("https://{path}");
    (endpoint.len() <= LIMIT - 4).then_some(endpoint)
}

pub fn local(s: &str) -> Option<&'static str> {
    let id = s.strip_prefix("violethue://")?.trim_end_matches('/');
    LOCAL.iter().copied().find(|v| *v == id)
}

pub fn local_file(s: &str) -> Option<String> {
    Some(format!("{ASSET_DIR}{}.html", local(s)?))
}

pub fn from_engine(s: &str) -> Option<String> {
    if let Some(name) = s
        .strip_prefix(ASSET_DIR)
        .and_then(|s| s.strip_suffix(".html"))
        && LOCAL.contains(&name)
    {
        return Some(format!("violethue://{name}"));
    }
    validated(s)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    Empty,
    Invalid,
    Open(String),
    Search(String),
}

pub fn safe_text(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')).take(200).collect()
}

/// Only public web schemes and a closed list of built-in pages are enterable.
/// A pasted address with credentials or a broken scheme must never leak to search.
pub fn validated(s: &str) -> Option<String> {
    if s.is_empty()
        || s.len() > LIMIT
        || s.contains(['\\', '\r', '\n', '\t'])
        || s.chars().any(char::is_control)
    {
        return None;
    }
    if let Some(page) = local(s) {
        return Some(format!("violethue://{page}"));
    }
    let (scheme, rest) = s.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.is_empty()
        || auth.contains('@')
        || auth.ends_with(':')
        || auth.chars().any(char::is_whitespace)
    {
        return None;
    }
    let u = Url::parse(s).ok()?;
    if u.port() == Some(0) || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let host = u.host_str()?;
    if !host.starts_with('[')
        && (host.len() > 253
            || host.trim_end_matches('.').split('.').any(|p| {
                p.is_empty()
                    || p.len() > 63
                    || p.starts_with('-')
                    || p.ends_with('-')
                    || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
    {
        return None;
    }
    (u.as_str().len() <= LIMIT).then(|| u.into())
}

pub fn classify(s: &str) -> Intent {
    let s = s.trim();
    if s.is_empty() {
        return Intent::Empty;
    }
    if s.len() > LIMIT || s.chars().any(char::is_control) || s.contains('\\') {
        return Intent::Invalid;
    }
    let first = s.split_whitespace().next().unwrap_or("");
    if first.contains("://") || s.starts_with("violethue:") {
        return validated(s).map_or(Intent::Invalid, Intent::Open);
    }
    let authority = first.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') || first.starts_with('/') || first.starts_with('.') {
        return Intent::Invalid;
    }
    let bare = authority.contains('.')
        || authority.starts_with('[')
        || authority.split(':').next() == Some("localhost");
    if bare && !s.chars().any(char::is_whitespace) {
        return validated(&format!("https://{s}")).map_or(Intent::Invalid, Intent::Open);
    }
    if authority.contains(':') || s.contains("://") || s.starts_with("www.") && s.contains(' ') {
        return Intent::Invalid;
    }
    Intent::Search(s.to_string())
}

/// Match Ladybird's exact top-level hostname, including subdomains, without a port.
pub fn site(input: &str) -> Option<String> {
    let url = Url::parse(input).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.');
    (!host.is_empty() && host.len() <= 253 && !host.contains(['*', '%'])).then(|| host.to_owned())
}

pub fn host(s: &str) -> String {
    if local(s).is_some() {
        return "VioletHue · On device".into();
    }
    let Some(u) = Url::parse(s).ok() else {
        return String::new();
    };
    let h = u.host_str().unwrap_or_default();
    u.port()
        .map_or_else(|| h.into(), |port| format!("{h}:{port}"))
}

pub fn display_title(title: &str, url: &str) -> String {
    if title.trim().is_empty() {
        host(url)
    } else {
        safe_text(title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destinations() {
        for (input, output) in [
            ("  Example.com  ", "https://example.com/"),
            (
                "https://Straße.de:764/a b#z",
                "https://xn--strae-oqa.de:764/a%20b#z",
            ),
            ("[::1]:8080/test", "https://[::1]:8080/test"),
            ("http://localhost:8000", "http://localhost:8000/"),
            (
                "example.com:9443/?q=x#two",
                "https://example.com:9443/?q=x#two",
            ),
            ("violethue://coast", "violethue://coast"),
        ] {
            assert_eq!(classify(input), Intent::Open(output.into()), "{input}");
        }
    }
    #[test]
    fn unsafe_pastes_never_become_queries() {
        for input in [
            "https:///broken",
            "bad..test",
            "javascript:alert(1)",
            "data:text/plain,hi",
            "file:///etc/passwd",
            "mail:foo",
            "https://me:p@example.com",
            "https://@example.com",
            "me@host.net",
            "https://bad example.com",
            "violethue://../other",
            "www.bad name.com",
            "http:/broken",
            "new.test:bogus",
            "//broken",
            "site.test:0",
            "https://a.b\nhidden",
            r"example.com\evil",
        ] {
            assert_eq!(classify(input), Intent::Invalid, "{input}");
        }
        assert!(validated(&"a".repeat(LIMIT + 1)).is_none());
    }
    #[test]
    fn queries_encode_literal_symbols() {
        assert_eq!(
            classify("  coastal walks "),
            Intent::Search("coastal walks".into())
        );
        for provider in Provider::ALL {
            let text = "rock & roll + 旅行#1";
            let query = provider.query(text, Some("https://meta.example")).unwrap();
            let url = Url::parse(&query).unwrap();
            assert_eq!(url.query_pairs().count(), 1);
            assert_eq!(url.query_pairs().next().unwrap().1, text);
        }
    }
    #[test]
    fn instance_endpoint_is_canonical_and_never_keeps_old_queries() {
        for (input, expected) in [
            ("  https://EXAMPLE.org/  ", "https://example.org/search"),
            (
                "https://example.org/search/?q=old#hi",
                "https://example.org/search",
            ),
            (
                "https://example.org:8443/meta/",
                "https://example.org:8443/meta/search",
            ),
            (
                "https://example.org/meta/search",
                "https://example.org/meta/search",
            ),
        ] {
            assert_eq!(searx_endpoint(input).as_deref(), Some(expected));
            assert_eq!(searx_endpoint(expected).as_deref(), Some(expected));
        }
        for bad in [
            "",
            "http://example.org",
            "https://user@host",
            "https://x:0",
            "https:///",
            "https://a.b/x y",
            "violethue://guide",
            "javascript:alert(1)",
        ] {
            assert!(Provider::SearXNG.query("private", Some(bad)).is_none());
        }
        assert!(Provider::SearXNG.query("private", None).is_none());
        assert!(Provider::Brave.query(&"&".repeat(LIMIT), None).is_none());
    }
    #[test]
    fn origin_and_internal_route_boundaries() {
        assert_eq!(
            host("https://sub.example.org:4321/a"),
            "sub.example.org:4321"
        );
        assert_eq!(host("https://example.org:443/"), "example.org");
        assert_eq!(
            from_engine(&local_file(GUIDE).unwrap()).as_deref(),
            Some(GUIDE)
        );
        assert!(from_engine("file:///violethue/other.html").is_none());
        assert_eq!(safe_text("first\u{202e}txt\n"), "firsttxt");
    }
}
