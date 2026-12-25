//! Local measurements for the development emulator. Never log an address,
//! title, draft or raw OS report. No additional timers or worker threads.
use engine::violet;
use violethue::{
    browser::{Browser, Panel},
    tabs::{Status, TAB_LIMIT},
    web::Engine,
};

pub struct Samples {
    seen: u16,
    last: Option<(u64, usize, bool)>,
    next: u64,
    largest: u32,
    count: u16,
    sequence: u16,
}

fn usage(report: &str) -> Option<(u32, u32)> {
    let entry = report
        .split_ascii_whitespace()
        .find_map(|s| s.strip_prefix("violethue="))?;
    let (main, surface) = entry.split_once('(')?.0.split_once('+')?;
    Some((main.parse().ok()?, surface.parse().ok()?))
}

impl Samples {
    pub fn new() -> Self {
        // Leave this out of the phone's render loop. This is the SDK's
        // device label, independent of host OS or emulator profile name.
        Self {
            last: None,
            next: 0,
            largest: 0,
            count: 0,
            sequence: 0,
            seen: if violet::sys("device") == "QEMU" {
                0
            } else {
                u16::MAX
            },
        }
    }

    // Sample on existing event-loop wakes while loading, then once when
    // all visible image jobs finish. A transient peak can fall between reads.
    pub fn observe<E: Engine>(&mut self, app: &Browser<E>) {
        if self.seen == u16::MAX || !app.focused || app.panel != Panel::Page || self.sequence >= 96
        {
            return;
        }
        let Some(tab) = app.tabs.current() else {
            return;
        };
        if !matches!(tab.status, Status::Loading(_) | Status::Ready) {
            return;
        }
        let reader = tab.current().reader_scroll.is_some();
        let key = (tab.id, app.live_count(), reader);
        let busy = tab.loading() || app.engine.has_work();
        if busy {
            self.last = None;
            if self.count >= 128 || app.now < self.next {
                return;
            }
            self.next = app.now + 80;
        } else if self.last == Some(key) {
            return;
        }
        let report = violet::sys("memory");
        let Some((main, surface)) = usage(&report) else {
            return;
        };
        self.count += 1;
        self.largest = self.largest.max(main + surface);
        if !busy {
            self.sequence += 1;
            let pool = report
                .split_ascii_whitespace()
                .find_map(|s| s.strip_prefix("apps_pool="))
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            violet::log(&format!(
                "VioletHue memory seq={} tabs={} live={} reader={} main={} surface={} max={} samples={} pool={}",
                self.sequence,
                app.tabs.all.len(),
                key.1,
                u8::from(reader),
                main,
                surface,
                self.largest,
                self.count,
                pool
            ));
            self.last = Some(key);
            self.largest = 0;
            self.count = 0;
            self.next = 0;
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
                (256, "full-deck")
            }
            (Panel::Page, Some(Status::Ready)) if app.tabs.index() == 0 => (128, "resumed"),
            (Panel::Page, Some(Status::Ready)) => (64, "sleeping"),
            (Panel::Pause, _) => (32, "pause"),
            _ => return,
        };
        if self.seen & tag != 0 {
            return;
        }
        self.seen |= tag;
        self.sample(app, name);
    }

    pub fn background<E: Engine>(&self, app: &Browser<E>) {
        if self.seen != u16::MAX && !app.focused {
            self.sample(app, "background");
        }
    }

    fn sample<E: Engine>(&self, app: &Browser<E>, name: &str) {
        let report = violet::sys("memory");
        let value = |key: &str| {
            report
                .split_ascii_whitespace()
                .find_map(|s| s.strip_prefix(key))
        };
        if let (Some((pages, surface)), Some(free)) = (
            usage(&report),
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
