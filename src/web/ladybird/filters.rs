//! Only the Ladybird thread builds a ruleset, once at startup and on edits.
//! A site change sends only the new exception list. No remote subscriptions.
use engine::shield::Protection;
use std::fmt::Write;

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Filters {
    pub policy: Protection,
    pub sites: Vec<String>,
}

fn rules(p: Protection) -> String {
    if !p.enabled {
        return String::new();
    }
    let mut out = String::new();
    p.append_native_rules(&mut out);
    if p.ads {
        out.push_str("/ads/\n/adserver/\n/adverts/\n/pagead/\n/ad_banner/\n");
    }
    if p.trackers {
        out.push_str(
            "/tracking/pixel.gif^\n/analytics/collect^\n/tracking.gif^\n/pixel/track.gif^\n",
        );
    }
    if p.cosmetic {
        for name in super::super::portable::blocking::MARKERS {
            writeln!(out, "##.{name}\n###{name}").unwrap();
        }
        out.push_str("##amp-ad\n##ad-slot\n##[data-ad-slot]\n##[data-ad-unit]\n##[id^=\"div-gpt-ad-\"]\n##[id^=\"google_ads_iframe_\"]\n");
    }
    out
}

impl Filters {
    pub fn apply(&self, previous: Option<&Self>) -> bool {
        let text = previous
            .is_none_or(|old| old.policy != self.policy)
            .then(|| rules(self.policy));
        let hosts = self.sites.join("\n");
        let (ptr, len) = text
            .as_ref()
            .map_or((std::ptr::null(), 0), |s| (s.as_ptr().cast(), s.len()));
        // SAFETY: the shim copies both spans synchronously on the web thread.
        unsafe { super::hue_filters(ptr, len, hosts.as_ptr().cast(), hosts.len()) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_rules_respect_controls() {
        let mut p = Protection::default();
        let all = rules(p);
        assert!(
            all.contains("||doubleclick.net^\n")
                && all.contains("##.ad-slot\n")
                && all.contains("$document")
        );
        p.ads = false;
        p.cosmetic = false;
        p.redirects = false;
        let trackers = rules(p);
        assert!(
            !trackers.contains("/ads/")
                && !trackers.contains("##")
                && !trackers.contains("$document")
        );
        assert!(trackers.contains("/tracking/pixel.gif"));
        p.enabled = false;
        assert!(rules(p).is_empty());
    }
}
