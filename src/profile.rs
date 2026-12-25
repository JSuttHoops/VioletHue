//! Only preferences and explicit pins go in the journal. Articles live separately.
use crate::address::{self, Provider};
use serde::{Deserialize, Serialize};

const SITE_LIMIT: usize = 128;

pub const PIN_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub url: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub pins: Vec<Pin>,
    pub provider: Option<Provider>,
    pub searx_endpoint: Option<String>,
    pub reading: crate::reading::Reading,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allowed_sites: Vec<String>,
    pub protection: engine::shield::Protection,
    pub reduced_motion: bool,
    pub solid_sheets: bool,
    pub larger_text: bool,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            pins: vec![],
            provider: Some(Provider::DuckDuckGo),
            searx_endpoint: None,
            reading: Default::default(),
            allowed_sites: vec![],
            protection: Default::default(),
            reduced_motion: false,
            solid_sheets: false,
            larger_text: false,
        }
    }
}
impl Profile {
    pub fn parse(raw: &str) -> Self {
        Self::decode(raw).unwrap_or_default()
    }
    pub(crate) fn decode(raw: &str) -> Option<Self> {
        if raw.len() > 512 * 1024 {
            return None;
        }
        let mut p: Self = serde_json::from_str(raw).ok()?;
        // Old profiles used null until the first provider choice.
        p.provider.get_or_insert(Provider::DuckDuckGo);
        p.searx_endpoint = p
            .searx_endpoint
            .as_deref()
            .and_then(address::searx_endpoint);
        let mut seen = std::collections::HashSet::new();
        p.allowed_sites
            .retain(|host| address::site(&format!("https://{host}/")).as_ref() == Some(host));
        p.allowed_sites.sort_unstable();
        p.allowed_sites.dedup();
        p.allowed_sites.truncate(SITE_LIMIT);
        p.pins.retain_mut(|pin| {
            let Some(url) = address::validated(&pin.url) else {
                return false;
            };
            pin.url = url;
            pin.title = address::safe_text(&pin.title);
            seen.insert(pin.url.clone())
        });
        p.pins.truncate(PIN_LIMIT);
        Some(p)
    }
    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("profile is JSON-safe")
    }
    pub fn toggle_site(&mut self, url: &str) -> bool {
        let Some(host) = address::site(url) else {
            return false;
        };
        match self.allowed_sites.binary_search(&host) {
            Ok(index) => {
                self.allowed_sites.remove(index);
            }
            Err(index) if self.allowed_sites.len() < SITE_LIMIT => {
                self.allowed_sites.insert(index, host)
            }
            Err(_) => return false,
        }
        true
    }
    pub fn pinned(&self, url: &str) -> bool {
        self.pins.iter().any(|p| p.url == url)
    }
    pub fn remove(&mut self, url: &str) {
        self.pins.retain(|p| p.url != url);
    }
    pub fn add(&mut self, url: &str, title: &str) -> bool {
        let Some(url) = address::validated(url) else {
            return false;
        };
        self.remove(&url);
        if self.pins.len() >= PIN_LIMIT {
            return false;
        }
        self.pins.insert(
            0,
            Pin {
                url,
                title: address::safe_text(title),
                offline: None,
            },
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_roundtrip() {
        let mut p = Profile {
            provider: Some(Provider::Brave),
            ..Profile::default()
        };
        assert!(p.add("https://safe.test/?q=blue", "Page"));
        assert!(!p.add("https://u:p@private/", "No"));
        let q = Profile::parse(&p.encode());
        assert!(q.pinned("https://safe.test/?q=blue"));
        assert_eq!(q.provider, p.provider);
        assert!(Profile::parse("bad data").pins.is_empty());
    }
    #[test]
    fn untrusted_store_is_cleaned() {
        let p = Profile::parse(
            r#"{"pins":[{"title":"x","url":"file:///x"},{"title":"a","url":"https://a.net"},{"title":"b","url":"https://a.net/"}]}"#,
        );
        assert_eq!(p.pins.len(), 1);
        assert_eq!(p.pins[0].title, "a");
    }
    #[test]
    fn full_profile_does_not_drop_pins() {
        let mut p = Profile::default();
        for n in 0..PIN_LIMIT {
            assert!(p.add(&format!("https://a.org/{n}"), "a"));
        }
        assert!(!p.add("https://b.org", "b"));
        assert!(p.pinned("https://a.org/0"));
    }
}
