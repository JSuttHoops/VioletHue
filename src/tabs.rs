//! Tabs own their navigation history. A preview cursor never changes the active view.
use crate::address::{self, display_title};
use crate::profile::Pin;
use std::collections::HashSet;

pub type Id = u64;
pub const TAB_LIMIT: usize = 12;
pub const HISTORY_LIMIT: usize = 64;
pub const UNDO_MS: u64 = 5500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Loading(u64),
    Ready,
    Failed(&'static str),
    Stopped,
    Paused,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub scroll: i32,
    // The web page and the extracted article wrap at different positions.
    pub reader_scroll: Option<i32>,
    pub offline: Option<u64>,
}
impl Entry {
    fn new(url: String) -> Self {
        Self {
            title: String::new(),
            url,
            scroll: 0,
            reader_scroll: None,
            offline: None,
        }
    }
}

#[derive(Debug)]
pub struct Tab {
    pub script: bool,
    pub lightweight: bool,
    pub id: Id,
    pub recent: u64,
    pub status: Status,
    history: Vec<Entry>,
    at: usize,
    /// Keyboard focus can be lost without saving what the person typed.
    pub(crate) protected_input: bool,
    pub(crate) hidden_since: Option<u64>,
    pub find: Option<(usize, usize)>,
    pub icon: Option<Vec<u32>>,
    pub history_flags: Option<u32>,
    pub revision: u64,
}
impl Tab {
    fn new(id: Id, url: String, now: u64) -> Self {
        Self {
            id,
            recent: 0,
            script: false,
            lightweight: false,
            status: Status::Loading(now),
            history: vec![Entry::new(url)],
            at: 0,
            protected_input: false,
            hidden_since: None,
            find: None,
            icon: None,
            history_flags: None,
            revision: 0,
        }
    }
    pub fn current(&self) -> &Entry {
        &self.history[self.at]
    }
    pub fn url(&self) -> &str {
        &self.current().url
    }
    pub fn label(&self) -> String {
        display_title(&self.current().title, self.url())
    }
    pub fn back(&self) -> bool {
        self.at > 0 || self.history_flags.is_some_and(|v| v & 1 != 0)
    }
    pub fn forward(&self) -> bool {
        self.at + 1 < self.history.len() || self.history_flags.is_some_and(|v| v & 2 != 0)
    }
    pub fn loading(&self) -> bool {
        matches!(self.status, Status::Loading(_))
    }
    pub fn start(&mut self, now: u64) {
        self.status = Status::Loading(now);
        self.icon = None;
        self.revision += 1;
        self.find = None;
    }
    pub fn set_scroll(&mut self, y: i32) {
        let next = y.max(0);
        let loading = self.loading();
        let entry = &mut self.history[self.at];
        let target = match &mut entry.reader_scroll {
            Some(reader) if !loading => reader,
            _ => &mut entry.scroll,
        };
        if *target != next {
            *target = next;
            self.revision += 1;
        }
    }
    pub(crate) fn set_offline(&mut self, id: u64) {
        self.history[self.at].offline = Some(id);
        self.set_reader(Some(0));
    }
    pub(crate) fn set_reader(&mut self, y: Option<i32>) {
        self.history[self.at].reader_scroll = y;
        self.revision += 1;
        self.find = None;
    }
    pub fn set_title(&mut self, s: &str) {
        self.history[self.at].title = address::safe_text(s);
    }
    pub fn redirect(&mut self, url: String) {
        if self.url() != url {
            self.history[self.at] = Entry::new(url);
        }
    }
    /// A fragment can change the displayed URL without starting another fetch.
    pub fn commit_location(&mut self, url: String) {
        if self.url() == url {
            return;
        }
        if self.loading() {
            self.redirect(url);
        } else {
            let mut entry = Entry::new(url);
            if self.status == Status::Ready
                && let (Ok(old), Ok(new)) =
                    (url::Url::parse(self.url()), url::Url::parse(&entry.url))
                && old.origin() == new.origin()
            {
                entry.title = self.current().title.clone();
            } else {
                self.icon = None;
                self.find = None;
            }
            self.push_entry(entry);
            self.status = Status::Ready;
        }
        self.revision += 1;
    }
    fn push_entry(&mut self, entry: Entry) {
        self.history.truncate(self.at + 1);
        self.history.push(entry);
        if self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.at = self.history.len() - 1;
    }
    pub fn navigate(&mut self, url: String, now: u64) {
        self.protected_input = false;
        if self.url() != url || self.current().offline.is_some() {
            self.push_entry(Entry::new(url));
        } else {
            self.set_reader(None);
            self.set_scroll(0);
        }
        self.start(now);
    }
    /// A local fragment uses the existing form state and the previous
    /// navigation entry's exact offset, even if we have scrolled since.
    pub(crate) fn revisit_anchor(
        &mut self,
        delta: i32,
        jump: impl FnOnce(&Entry) -> Option<i32>,
    ) -> bool {
        if self.status != Status::Ready || self.current().reader_scroll.is_some() {
            return false;
        }
        let Some(at) = self.at.checked_add_signed(delta as isize) else {
            return false;
        };
        let Some(entry) = self.history.get(at) else {
            return false;
        };
        if entry.reader_scroll.is_some() || !(self.url().contains('#') || entry.url.contains('#')) {
            return false;
        }
        let Some(y) = jump(entry) else {
            return false;
        };
        self.at = at;
        self.find = None;
        self.revision += 1;
        self.set_scroll(y);
        true
    }
    pub fn move_by(&mut self, delta: i32, now: u64) -> bool {
        if (delta == -1 && self.back()) || (delta == 1 && self.forward()) {
            self.protected_input = false;
            self.at = (self.at as i32 + delta).clamp(0, self.history.len() as i32 - 1) as usize;
            self.start(now);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub id: Option<Id>,
    pub title: String,
    pub url: String,
}

#[derive(Default)]
pub struct Tabs {
    pub all: Vec<Tab>,
    active: Option<Id>,
    serial: Id,
    visits: u64,
    pub closed: Option<(String, u64)>,
    pub(crate) closed_script: bool,
    pub(crate) closed_offline: Option<u64>,
}
impl Tabs {
    pub fn active(&self) -> Option<Id> {
        self.active
    }
    pub fn current(&self) -> Option<&Tab> {
        self.by_id(self.active?)
    }
    pub fn current_mut(&mut self) -> Option<&mut Tab> {
        self.by_id_mut(self.active?)
    }
    pub fn by_id(&self, id: Id) -> Option<&Tab> {
        self.all.iter().find(|t| t.id == id)
    }
    pub fn by_id_mut(&mut self, id: Id) -> Option<&mut Tab> {
        self.all.iter_mut().find(|t| t.id == id)
    }
    pub fn index(&self) -> usize {
        self.all
            .iter()
            .position(|t| Some(t.id) == self.active)
            .unwrap_or(0)
    }
    pub fn create(&mut self, url: String, now: u64) -> Option<Id> {
        if self.all.len() >= TAB_LIMIT {
            return None;
        }
        self.serial += 1;
        let id = self.serial;
        self.all.push(Tab::new(id, url, now));
        self.select(id);
        Some(id)
    }
    pub fn select(&mut self, id: Id) -> bool {
        if self.by_id(id).is_none() {
            return false;
        }
        self.visits += 1;
        let visits = self.visits;
        self.active = Some(id);
        self.by_id_mut(id).unwrap().recent = visits;
        true
    }
    pub fn close(&mut self, id: Id, now: u64) -> bool {
        let Some(i) = self.all.iter().position(|t| t.id == id) else {
            return false;
        };
        let closed = self.all.remove(i);
        self.closed_script = closed.script;
        self.closed_offline = closed.current().offline;
        self.closed = Some((closed.url().to_owned(), now + UNDO_MS));
        if self.active == Some(id) {
            self.active = self.all.iter().max_by_key(|t| t.recent).map(|t| t.id);
        }
        true
    }
    pub fn match_url(&self, url: &str) -> Option<Id> {
        self.all
            .iter()
            .filter(|t| t.url() == url)
            .max_by_key(|t| t.recent)
            .map(|t| t.id)
    }
    pub fn pause_candidate(&self, live: &HashSet<Id>, limit: usize) -> Option<Id> {
        if live.len() < limit {
            return None;
        }
        self.all
            .iter()
            .filter(|t| live.contains(&t.id))
            .min_by_key(|t| t.recent)
            .map(|t| t.id)
    }
    pub fn suggestions(&self, q: &str, pins: &[Pin]) -> Vec<Suggestion> {
        let q = q.trim().to_lowercase();
        // Rank borrowed fields. Only the three or four visible suggestions
        // need to own a copy of a potentially long URL.
        let tabs = self
            .all
            .iter()
            .map(|t| (Some(t.id), t.recent, t.current().title.as_str(), t.url()));
        let pins = pins
            .iter()
            .enumerate()
            .map(|(i, p)| (None, u64::MAX - i as u64, p.title.as_str(), p.url.as_str()));
        let mut matches = Vec::new();
        for (id, recency, title, url) in tabs.chain(pins) {
            let folded = if q.is_empty() {
                String::new()
            } else {
                title.to_lowercase()
            };
            let rank = if folded.starts_with(&q) {
                0
            } else {
                let host = address::host(url).to_lowercase();
                if host.starts_with(&q) {
                    0
                } else if host.contains(&q) || folded.contains(&q) {
                    1
                } else {
                    continue;
                }
            };
            matches.push((
                (rank, id.is_none(), std::cmp::Reverse(recency)),
                id,
                title,
                url,
            ));
        }
        matches.sort_unstable_by_key(|(key, ..)| *key);
        let mut seen = HashSet::new();
        let mut open = 0;
        let mut saved = 0;
        matches
            .into_iter()
            .filter_map(|(_, id, title, url)| {
                if !seen.insert(url) {
                    return None;
                }
                if q.is_empty() {
                    if id.is_some() {
                        open += 1;
                        if open > 3 {
                            return None;
                        }
                    } else {
                        saved += 1;
                        if saved > 1 {
                            return None;
                        }
                    }
                }
                Some(Suggestion {
                    id,
                    title: display_title(title, url),
                    url: url.to_owned(),
                })
            })
            .take(if q.is_empty() { 4 } else { 3 })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn add(t: &mut Tabs, path: &str, title: &str) -> Id {
        let id = t.create(format!("https://{path}"), 0).unwrap();
        t.current_mut().unwrap().set_title(title);
        id
    }
    #[test]
    fn closing_active_prefers_last_visited_and_ids_do_not_recycle() {
        let mut t = Tabs::default();
        let a = add(&mut t, "a.test", "A");
        let b = add(&mut t, "b.test", "B");
        let c = add(&mut t, "c.test", "C");
        t.select(a);
        t.select(c);
        assert_eq!(t.pause_candidate(&HashSet::from([a, b, c]), 3), Some(b));
        assert_eq!(t.pause_candidate(&HashSet::from([a, c]), 2), Some(a));
        assert_eq!(t.pause_candidate(&HashSet::new(), 2), None);
        t.close(c, 5);
        assert_eq!(t.active(), Some(a));
        assert_eq!(t.closed, Some(("https://c.test".into(), 5 + UNDO_MS)));
        assert!(!t.select(c));
        assert!(add(&mut t, "d.test", "D") > c);
    }
    #[test]
    fn empty_and_ranked_suggestions_are_local_and_deduplicated() {
        let mut t = Tabs::default();
        let a = add(&mut t, "a.test", "The tide");
        let b = add(&mut t, "b.test", "Tide tables");
        let c = add(&mut t, "a.test", "The tide");
        add(&mut t, "b.test#1", "Other");
        let pins = vec![
            Pin {
                title: "Tide tables".into(),
                offline: None,
                url: "https://b.test".into(),
            },
            Pin {
                title: "Tide story".into(),
                offline: None,
                url: "https://a.test/?q=x".into(),
            },
        ];
        let m = t.suggestions("TIDE", &pins);
        assert_eq!(
            m.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![Some(b), None, Some(c)]
        );
        assert!(!m.iter().any(|s| s.id == Some(a)));
        assert_eq!(t.suggestions("", &pins).len(), 4);
        assert!(t.suggestions("nonexistent", &pins).is_empty());
    }
    #[test]
    fn history_restores_offset_and_trims_forward_branch() {
        let mut t = Tab::new(1, "https://a/".into(), 0);
        t.set_scroll(320);
        t.navigate("https://b/".into(), 10);
        t.redirect("https://b/final".into());
        assert!(t.move_by(-1, 12));
        assert_eq!(t.current().scroll, 320);
        assert!(t.forward());
        t.navigate("https://c/".into(), 30);
        assert!(!t.forward());
        assert!(!t.move_by(8, 31));
        for i in 0..100 {
            t.navigate(format!("https://a/{i}"), 40);
        }
        assert_eq!(t.history.len(), HISTORY_LIMIT);
    }
    #[test]
    fn cap_requires_consent() {
        let mut t = Tabs::default();
        let a = add(&mut t, "a.test", "A");
        assert_eq!(t.pause_candidate(&HashSet::from([a]), 2), None);
        let b = add(&mut t, "b.test", "B");
        assert_eq!(t.pause_candidate(&HashSet::from([a, b]), 2), Some(a));
        t.by_id_mut(a).unwrap().status = Status::Paused;
        assert_eq!(t.pause_candidate(&HashSet::from([b]), 2), None);
        while t.all.len() < TAB_LIMIT {
            add(&mut t, "c.test", "C");
        }
        assert!(t.create("https://d/".into(), 0).is_none());
    }
}
