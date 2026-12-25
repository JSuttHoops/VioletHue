//! Tab lifecycle, navigation history and the live renderer budget.
use super::*;

impl<E: Engine> Browser<E> {
    pub fn can_zoom(&self) -> bool {
        E::CAN_ZOOM && (!E::FULL || self.tabs.current().is_some_and(|t| t.script))
    }
    pub(super) fn detach_view(&mut self, id: Id) {
        self.live.remove(&id);
        if self.visible == Some(id) {
            self.visible = None;
        }
        if self.focus.map(|f| f.0) == Some(id) {
            self.focus = None;
        }
    }
    pub(super) fn discard(&mut self, id: Id) {
        self.detach_view(id);
        self.engine.close(id);
    }
    fn open_view(&mut self, id: Id) {
        let Some(t) = self.tabs.by_id_mut(id) else {
            return;
        };
        t.start(self.now);
        let created = if t.script {
            if let crate::web::ScriptState::Failed(reason) = self.engine.scripts() {
                t.status = Status::Failed(reason);
                self.dirty = true;
                return;
            }
            self.engine.create_script(id, PAGE_H)
        } else {
            self.engine.create(id, PAGE_H)
        };
        if !created {
            t.status = Status::Failed("Couldn’t start this page");
            self.dirty = true;
            return;
        }
        self.live.insert(id);
        if let Some(t) = self.tabs.by_id(id) {
            self.engine
                .set_lightweight(id, t.lightweight || t.current().reader_scroll.is_some());
            let request = if let Some(copy) = t.current().offline {
                let Some(source) = self
                    .library
                    .as_ref()
                    .and_then(|l| l.article(copy, t.url()).ok())
                else {
                    self.discard(id);
                    self.tabs.by_id_mut(id).unwrap().status =
                        Status::Failed("Offline copy unavailable");
                    self.dirty = true;
                    self.sync_focus();
                    return;
                };
                Request::Offline(t.url().to_owned(), source)
            } else {
                Request::Load(t.url().to_owned(), t.current().scroll)
            };
            self.engine.send(id, request);
        }
        self.sync_focus();
    }
    // Upgrade the committed destination in place. Keep the original tab,
    // history, and deck position, even when the engine slot needs a prompt.
    pub(super) fn use_scripts(&mut self, id: Id, location: String) {
        if !E::FULL || self.engine.scripts() != crate::web::ScriptState::Ready {
            return;
        }
        let Some(url) = address::validated(&location) else {
            return;
        };
        let Some(tab) = self.tabs.by_id_mut(id) else {
            return;
        };
        if !tab.loading() || tab.script || tab.lightweight || tab.current().offline.is_some() {
            return;
        }
        tab.redirect(url);
        tab.script = true;
        self.pause_view(id);
        if self.tabs.active() == Some(id) && self.require_space(Pending::Restore(id, false)) {
            self.open_view(id);
        }
    }

    fn require_space(&mut self, pending: Pending) -> bool {
        if self.live.is_empty() {
            return true;
        }
        let wants_script = match &pending {
            Pending::New(_, script) => *script,
            Pending::Restore(id, _) | Pending::Traverse(id, _) | Pending::Replace(id, _) => {
                self.tabs.by_id(*id).is_some_and(|t| t.script)
            }
            Pending::Offline(_) => false,
        };
        let candidate = if self.engine.needs_single_view() {
            // Do not open a document into an already tight pool. Ask before
            // discarding input, even when the protected view is still active.
            let protected = self
                .tabs
                .all
                .iter()
                .find(|t| self.live.contains(&t.id) && t.protected_input)
                .map(|t| t.id);
            if protected.is_none() {
                while let Some(id) = self.live.iter().copied().next() {
                    self.pause_view(id);
                }
            }
            protected
        } else {
            // Only one live WebContent document, even when the portable
            // engine has a spare slot. Keep the normal edited-form prompt.
            self.tabs
                .all
                .iter()
                .find(|t| wants_script && t.script && self.live.contains(&t.id))
                .map(|t| t.id)
                .or_else(|| self.tabs.pause_candidate(&self.live, E::LIMIT))
        };
        if let Some(id) = candidate {
            // A static page without user edits can always be reconstructed
            // from its history and scroll offset. Keep typing uninterrupted.
            if self.tabs.by_id(id).is_some_and(|tab| !tab.protected_input) {
                self.pause_view(id);
                return true;
            }
            self.paused = Some(id);
            self.pending = Some(pending);
            self.change(Panel::Pause);
            false
        } else {
            true
        }
    }
    pub(super) fn open_pin(&mut self, url: String) {
        let Some(pin) = self.prefs.pins.iter().find(|p| p.url == url) else {
            self.alert("Pin removed");
            return;
        };
        if let Some(tab) = self
            .tabs
            .all
            .iter()
            .filter(|tab| tab.url() == url && tab.current().offline == pin.offline)
            .max_by_key(|t| t.recent)
        {
            self.switch(tab.id);
        } else if let Some(copy) = pin.offline {
            let title = pin.title.clone();
            if self.tabs.all.len() >= TAB_LIMIT {
                self.alert("Close a tab to open another");
                return;
            }
            if !self.require_space(Pending::Offline(url.clone())) {
                return;
            }
            if let Some(id) = self.tabs.create(url, self.now) {
                let tab = self.tabs.by_id_mut(id).unwrap();
                tab.set_offline(copy);
                tab.set_title(&title);
                self.change(Panel::Page);
                self.editor.clear();
                self.toast = None;
                self.open_view(id);
            }
        } else {
            self.open(&url, true);
        }
    }
    pub(super) fn open(&mut self, value: &str, new: bool) {
        self.open_mode(value, new, false);
    }
    pub(super) fn open_mode(&mut self, value: &str, new: bool, script: bool) {
        let Some(url) = address::validated(value) else {
            self.alert("Check this address");
            return;
        };
        #[cfg(feature = "media")]
        if let Some(player) = crate::media::Player::open(&url, self.prefs.protection) {
            self.change(Panel::Page);
            self.velocity = 0.;
            self.press = None;
            self.keyboard = false;
            self.opening = false;
            self.player = Some(player);
            self.dirty = true;
            return;
        }
        if new || self.tabs.active().is_none() {
            if self.tabs.all.len() >= TAB_LIMIT {
                self.alert("Close a tab to open another");
                return;
            }
            if !self.require_space(Pending::New(url.clone(), script)) {
                return;
            }
            let Some(id) = self.tabs.create(url, self.now) else {
                return;
            };
            self.tabs.by_id_mut(id).unwrap().script = script;
            self.change(Panel::Page);
            self.open_view(id);
        } else if let Some(id) = self.tabs.active() {
            if !self.live.contains(&id) && !self.require_space(Pending::Replace(id, url.clone())) {
                return;
            }
            self.change(Panel::Page);
            let tab = self.tabs.current_mut().unwrap();
            if tab.status == Status::Ready
                && url.contains('#')
                && let Some(y) = self.engine.jump(id, &url, None)
            {
                tab.commit_location(url);
                tab.set_scroll(y);
                tab.find = None;
            } else {
                tab.navigate(url.clone(), self.now);
                if self.live.contains(&id) {
                    self.engine.set_lightweight(id, tab.lightweight);
                    self.send(Request::Load(url, 0));
                } else {
                    self.open_view(id);
                }
            }
        }
        self.editor.clear();
        self.toast = None;
    }
    pub(super) fn switch(&mut self, id: Id) {
        self.select_view(id, false);
    }
    pub(super) fn select_view(&mut self, id: Id, retry: bool) {
        let Some(tab) = self.tabs.by_id(id) else {
            self.alert("This tab has closed");
            return;
        };
        // Returning to a stopped or failed page must not start a request.
        let load = !self.live.contains(&id)
            && (retry || !matches!(tab.status, Status::Stopped | Status::Failed(_)));
        if load && !self.require_space(Pending::Restore(id, retry)) {
            return;
        }
        self.tabs.select(id);
        self.change(Panel::Page);
        if load {
            self.open_view(id);
        }
        self.editor = Editor::default();
    }
    pub(super) fn traverse(&mut self, d: i32) {
        let Some(id) = self.tabs.active() else { return };
        if !self
            .tabs
            .current()
            .is_some_and(|t| (d == -1 && t.back()) || (d == 1 && t.forward()))
        {
            return;
        }
        if !self.live.contains(&id) && !self.require_space(Pending::Traverse(id, d)) {
            return;
        }
        if let Some(tab) = self.tabs.current_mut()
            && tab.revisit_anchor(d, |entry| {
                self.engine.jump(id, &entry.url, Some(entry.scroll))
            })
        {
            self.change(Panel::Page);
            return;
        }
        if let Some(t) = self.tabs.current_mut()
            && t.move_by(d, self.now)
        {
            let fallback = t.script
                && t.history_flags
                    .is_some_and(|flags| flags & (if d < 0 { 1 } else { 2 }) == 0);
            let offline = t.current().offline.is_some();
            if offline || fallback {
                t.script = false;
                t.history_flags = None;
            }
            let r = Request::Traverse(d, t.url().into(), t.current().scroll);
            self.change(Panel::Page);
            if offline || fallback {
                self.discard(id);
            }
            if self.live.contains(&id) {
                self.send(r);
            } else {
                self.open_view(id);
            }
        }
    }
    pub(super) fn search(&mut self, new: bool) {
        self.return_to = self.panel;
        self.query_new = new || self.tabs.active().is_none();
        let draft = if self.query_new {
            ""
        } else {
            self.tabs.current().unwrap().url()
        };
        self.editor = Editor::new(draft);
        self.change(Panel::Search);
    }
    pub(super) fn submit(&mut self) {
        match address::classify(&self.editor.value) {
            Intent::Empty => {}
            Intent::Invalid => self.alert("Check this address"),
            Intent::Open(url) => self.open(&url, self.query_new),
            Intent::Search(q) => {
                // A missing or rejected instance must not silently route a
                // query to a different provider, even after saving settings.
                if let Some(p) = self.prefs.provider
                    && (p != Provider::SearXNG || self.prefs.searx_endpoint.is_some())
                {
                    if let Some(url) = p.query(&q, self.prefs.searx_endpoint.as_deref()) {
                        self.open(&url, self.query_new);
                    } else {
                        self.alert("Check the engine or shorten the search");
                    }
                } else {
                    self.act(Action::Providers);
                }
            }
        }
    }
    pub(super) fn close_tab(&mut self, id: Id) {
        if !self.tabs.close(id, self.now) {
            return;
        }
        self.discard(id);
        self.deck = self.deck.min(self.tabs.all.len().saturating_sub(1));
        self.slide = Glide::fixed(self.deck as f32);
        if self.tabs.all.is_empty() {
            self.change(Panel::Page);
            self.search(true);
        } else if !matches!(self.panel, Panel::Deck | Panel::Tabs) {
            let next = self.tabs.active().unwrap();
            self.switch(next);
        } else {
            self.sync_focus();
        }
        self.toast = None;
    }
    pub(super) fn show_deck(&mut self) {
        if self.tabs.all.is_empty() {
            self.search(true);
            return;
        }
        self.deck = self.tabs.index();
        self.slide = Glide::fixed(self.deck as f32);
        self.change(Panel::Deck);
    }
    pub fn center(&mut self, i: usize) {
        self.deck = i.min(self.tabs.all.len().saturating_sub(1));
        self.slide = Glide::between(
            self.slide.value(self.now),
            self.deck as f32,
            self.now,
            260,
            self.prefs.reduced_motion,
        );
        self.dirty = true;
    }
}
