//! Local measurements for the development emulator. Each phase is sampled
//! once per launch. Never log an address, title, draft or the raw OS report.
use engine::violet;
use violethue::{
    browser::{Browser, Panel},
    tabs::{Status, TAB_LIMIT},
    web::Engine,
};

pub struct Samples {
    seen: u16,
}

impl Samples {
    pub fn new() -> Self {
        // Leave this out of the phone's render loop. This is the SDK's
        // device label, independent of host OS or emulator profile name.
        Self {
            seen: if violet::sys("device") == "QEMU" {
                0
            } else {
                u16::MAX
            },
        }
    }

    pub fn presented<E: Engine>(&mut self, app: &Browser<E>) {
        if self.seen == u16::MAX {
            return;
        }
        let (tag, name) = match (app.panel, app.tabs.current().map(|t| t.status)) {
            (Panel::Search, None) => (1, "field"),
            (Panel::Page, Some(Status::Loading(_))) => (2, "loading"),
            (Panel::Page, Some(Status::Ready)) if app.tabs.all.len() == 1 => (4, "page"),
            (Panel::Deck, _) => (8, "deck"),
            (Panel::Page, Some(Status::Ready)) if app.tabs.all.len() == TAB_LIMIT => {
                if app.live_count() == 1 {
                    (512, "idle-deck")
                } else {
                    (256, "full-deck")
                }
            }
            (Panel::Page, Some(Status::Ready)) if app.live_count() == 1 => (64, "sleeping"),
            (Panel::Page, Some(Status::Ready)) if self.seen & 64 != 0 => (128, "resumed"),
            (Panel::Page, Some(Status::Ready)) => (16, "multiple"),
            (Panel::Pause, _) => (32, "pause"),
            _ => return,
        };
        if self.seen & tag != 0 {
            return;
        }
        self.seen |= tag;
        let report = violet::sys("memory");
        let value = |key: &str| {
            report
                .split_ascii_whitespace()
                .find_map(|s| s.strip_prefix(key))
        };
        let Some((pages, surface)) = value("violethue=")
            .and_then(|s| s.split_once('('))
            .and_then(|(s, _)| s.split_once('+'))
        else {
            return;
        };
        if let (Ok(pages), Ok(surface), Some(free)) = (
            pages.parse::<u32>(),
            surface.parse::<u32>(),
            value("free=").and_then(|s| s.parse::<u32>().ok()),
        ) {
            violet::log(&format!(
                "VioletHue sample {name} {}ms main={pages}KiB surface={surface}KiB pool_free={free}KiB tabs={} live={}",
                app.now,
                app.tabs.all.len(),
                app.live_count()
            ));
        }
    }
}
