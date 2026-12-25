//! Handle each browser command once, regardless of its input source.
use super::*;

impl<E: Engine> Browser<E> {
    // Do no article work while browsing or playing a video. Recheck the
    // active document when a relevant sheet opens, including SPA updates.
    fn inspect_article(&mut self) {
        if let Some(t) = self.tabs.current()
            && t.script
            && t.status == Status::Ready
            && t.current().reader_scroll.is_none()
            && address::site(t.url()).is_some()
        {
            self.engine.send(t.id, Request::InspectArticle);
        }
    }
    pub(super) fn dismiss(&mut self) {
        if self.keyboard {
            self.act(Action::DismissKeyboard);
            return;
        }
        let next = match self.panel {
            Panel::Page => {
                self.act(Action::Home);
                return;
            }
            Panel::Search => {
                self.editor = Editor::default();
                self.return_to
            }
            Panel::Providers => self.choose_from,
            Panel::Instance => Panel::Providers,
            Panel::Clear | Panel::Shield => Panel::Settings,
            Panel::Pin | Panel::Info => {
                self.recent_pin = None;
                Panel::Menu
            }
            Panel::Pause => {
                self.pending = None;
                self.paused = None;
                self.editor = Editor::default();
                Panel::Page
            }
            Panel::Tabs if self.tabs.active().is_some() => Panel::Deck,
            Panel::Find => {
                self.editor = Editor::default();
                Panel::Page
            }
            _ => Panel::Page,
        };
        if next == Panel::Page
            && let Some(tab) = self.tabs.current()
            && tab.status == Status::Paused
        {
            // Closing the selected card leaves a sleeping neighbor in the deck.
            self.switch(tab.id);
            return;
        }
        self.change(next);
    }
    pub fn act(&mut self, a: Action) {
        use Action::*;
        if !self.focused {
            return;
        }
        self.dirty = true;
        match a {
            Idle | Page => {}
            Home => self.home = self.release_page(Pending::Home),
            InstallFlower if self.panel == Panel::Settings => self.install_flower = true,
            Dismiss => self.dismiss(),
            SiteLink(i) if self.panel == Panel::Navigation => {
                if let Some((_, url)) = self
                    .site_links
                    .as_deref()
                    .and_then(|links| links.get(i))
                    .cloned()
                {
                    self.open(&url, false);
                }
            }
            Back if self.panel == Panel::Navigation => self.change(Panel::Page),
            Back => self.traverse(-1),
            Forward => self.traverse(1),
            Reload => {
                if let Some(id) = self.tabs.active() {
                    self.change(Panel::Page);
                    let tab = self.tabs.current_mut().unwrap();
                    if tab.current().offline.is_some()
                        || (tab.script && tab.current().reader_scroll.is_some())
                    {
                        self.discard(id);
                        self.select_view(id, true);
                    } else if tab.loading() {
                        tab.status = Status::Stopped;
                        self.send(Request::Stop);
                    } else if matches!(
                        tab.status,
                        Status::Failed(_) | Status::Paused | Status::Stopped
                    ) || self.live != Some(id)
                    {
                        self.discard(id);
                        self.select_view(id, true);
                    } else {
                        tab.start(self.now);
                        self.send(Request::Reload);
                    }
                }
            }
            New => self.search(true),
            Edit => self.search(false),
            SelectAddress => {
                self.editor.selected = !self.editor.value.is_empty();
                self.editor.cursor = self.editor.value.len();
            }
            Caret(byte) => {
                if matches!(self.panel, Panel::Search | Panel::Find | Panel::Instance)
                    && self.editor.value.is_char_boundary(byte)
                {
                    self.editor.selected = false;
                    self.editor.cursor = byte;
                    self.cursor_blink = self.now;
                }
            }
            ToggleEngine => {
                if E::FULL
                    && let Some(tab) = self.tabs.current_mut()
                    && tab.current().offline.is_none()
                    && !tab.protected_input
                {
                    let id = tab.id;
                    tab.lightweight = !tab.lightweight;
                    tab.script = false;
                    tab.history_flags = None;
                    tab.set_reader(None);
                    self.discard(id);
                    self.select_view(id, true);
                }
            }
            Menu => {
                if self.tabs.current().is_some() {
                    self.inspect_article();
                    self.change(Panel::Menu)
                } else {
                    self.change(Panel::Settings)
                }
            }
            Deck => self.show_deck(),
            Center(i) => {
                if let Some(tab) = self.tabs.all.get(i) {
                    let from_deck = self.panel == Panel::Deck;
                    self.switch(tab.id);
                    // A restore may need permission to put another tab to sleep.
                    // Only animate once the selection has actually succeeded.
                    if from_deck && self.panel == Panel::Page {
                        self.sheet =
                            Glide::between(0., 1., self.now, 300, self.prefs.reduced_motion);
                    }
                }
            }
            Pick(id) => self.switch(id),
            Close(id) => self.close_tab(id),
            Undo => {
                if let Some((url, until)) = self.tabs.closed.take()
                    && self.now < until
                {
                    if let Some(copy) = self.tabs.closed_offline.take() {
                        if self
                            .prefs
                            .pins
                            .iter()
                            .any(|p| p.url == url && p.offline == Some(copy))
                        {
                            self.open_pin(url);
                        } else {
                            self.alert("Offline copy removed");
                        }
                    } else {
                        self.open_mode(&url, true, self.tabs.closed_script);
                    }
                }
            }
            List => self.change(Panel::Tabs),
            Pins => self.change(Panel::Pins),
            OpenLink => {
                if let Some(url) = self.link_target.clone() {
                    self.open(&url, true);
                }
            }
            OpenPin(url) => self.open_pin(url),
            Remove(url) => {
                self.prefs.remove(&url);
                self.changed_prefs();
            }
            Save => {
                self.inspect_article();
                if let Some(t) = self.tabs.current() {
                    let url = t.url().to_owned();
                    if self.prefs.pinned(&url) {
                        self.prefs.remove(&url);
                        self.changed_prefs();
                        self.alert("Pin removed");
                    } else {
                        self.recent_pin = Some(Pin {
                            url,
                            title: t.label(),
                            offline: None,
                        });
                        self.download = false;
                        self.download_slide = Glide::fixed(0.);
                        self.change(Panel::Pin);
                    }
                }
            }
            ToggleDownload if self.panel == Panel::Pin && self.can_download() => {
                self.download = !self.download;
                self.download_slide = Glide::between(
                    self.download_slide.value(self.now),
                    if self.download { 1. } else { 0. },
                    self.now,
                    165,
                    self.prefs.reduced_motion,
                );
                self.dirty = true;
            }
            ConfirmPin if self.panel == Panel::Pin => {
                let download = self.download && self.can_download();
                if let Some(p) = self.recent_pin.take() {
                    self.change(Panel::Page);
                    if self.prefs.add(&p.url, &p.title) {
                        if download {
                            self.prefs.pins[0].offline = self
                                .tabs
                                .active()
                                .and_then(|id| self.engine.article(id))
                                .and_then(|body| {
                                    self.library.as_ref()?.download(&p.url, &body).ok()
                                });
                        }
                        self.changed_prefs();
                        self.alert(if self.prefs.pins[0].offline.is_some() {
                            "Saved for offline reading"
                        } else if self.download {
                            "Pinned · Download failed"
                        } else {
                            "Saved to pins"
                        });
                    } else {
                        self.alert("Couldn’t save this address");
                    }
                }
            }
            Clear => self.change(Panel::Clear),
            ConfirmClear if self.panel == Panel::Clear => {
                self.prefs.pins.clear();
                self.recent_pin = None;
                self.invalidate_previews = true;
                self.changed_prefs();
                self.change(Panel::Settings);
                self.alert("Pins cleared");
            }
            Settings => self.change(Panel::Settings),
            Shield => self.change(Panel::Shield),
            ToggleSite(host) if self.panel == Panel::Shield && self.prefs.protection.enabled => {
                let Some(tab) = self.tabs.current() else {
                    return;
                };
                if tab.current().offline.is_some()
                    || address::site(tab.url()).as_ref() != Some(&host)
                {
                    return;
                }
                if !self.prefs.toggle_site(tab.url()) {
                    self.alert("Site exception limit reached");
                    return;
                }
                let allowed = self.prefs.allowed_sites.contains(&host);
                self.changed_prefs();
                self.persist();
                if self.prefs.allowed_sites.contains(&host) != allowed {
                    return;
                }
                self.engine.set_allowed_sites(&self.prefs.allowed_sites);
                // Avoid discarding form edits or silently resubmitting a POST.
                self.alert("Saved for this site. Reload to apply");
            }
            ToggleProtection(filter) if self.panel == Panel::Shield => {
                let policy = &mut self.prefs.protection;
                if filter != Filter::Master && !policy.enabled {
                    return;
                }
                let option = match filter {
                    Filter::Master => &mut policy.enabled,
                    Filter::Ads => &mut policy.ads,
                    Filter::Trackers => &mut policy.trackers,
                    Filter::Redirects => &mut policy.redirects,
                    Filter::CleanLinks => &mut policy.clean_links,
                    Filter::Cosmetic => &mut policy.cosmetic,
                };
                *option ^= true;
                self.engine.set_protection(*policy);
                self.changed_prefs();
            }
            Pref(p) => {
                match p {
                    crate::browser::Pref::Motion => self.prefs.reduced_motion ^= true,
                    crate::browser::Pref::Solid => self.prefs.solid_sheets ^= true,
                    crate::browser::Pref::Larger => self.prefs.larger_text ^= true,
                }
                self.changed_prefs();
            }
            Providers => {
                self.choose_from = self.panel;
                self.change(Panel::Providers);
            }
            Provider(crate::address::Provider::SearXNG) if self.panel == Panel::Providers => {
                let field = Editor::new(self.prefs.searx_endpoint.as_deref().unwrap_or_default());
                self.saved_editor = Some(std::mem::replace(&mut self.editor, field));
                self.change(Panel::Instance);
            }
            InstanceDirectory if self.panel == Panel::Providers => {
                self.open("https://searx.space/", true);
            }
            ForgetInstance if self.panel == Panel::Instance => {
                self.prefs.searx_endpoint = None;
                if self.prefs.provider == Some(crate::address::Provider::SearXNG) {
                    self.prefs.provider = Some(crate::address::Provider::DuckDuckGo);
                }
                self.changed_prefs();
                self.change(Panel::Providers);
            }
            Provider(p) if self.panel == Panel::Providers => {
                self.prefs.provider = Some(p);
                self.changed_prefs();
                self.change(self.choose_from);
            }
            Key(k) => self.key(k),
            ConfirmPause => {
                if let Some(id) = self.paused.take() {
                    self.pause_view(id);
                }
                match self.pending.take() {
                    Some(Pending::New(url, script)) => self.open_mode(&url, true, script),
                    Some(Pending::Offline(url)) => self.open_pin(url),
                    Some(Pending::Restore(id, retry)) => self.select_view(id, retry),
                    Some(Pending::Home) => self.home = true,
                    _ => self.change(Panel::Page),
                }
            }
            Copy => {
                if let Some(url) = self
                    .link_target
                    .take()
                    .or_else(|| self.tabs.current().map(|t| t.url().to_owned()))
                {
                    self.clipboard = Some(url);
                    self.change(Panel::Page);
                    self.alert("Copied inside VioletHue");
                }
            }
            Info => self.change(Panel::Info),
            Reader => {
                if let Some(tab) = self.tabs.current_mut()
                    && tab.status == Status::Ready
                    && self.engine.reader_available(tab.id)
                {
                    if tab.current().offline.is_some() {
                        let url = tab.url().to_owned();
                        self.open(&url, false);
                        return;
                    }
                    let into = tab.current().reader_scroll.is_none().then_some(0);
                    let script = tab.script;
                    let id = tab.id;
                    tab.set_reader(into);
                    if script {
                        tab.history_flags = None;
                        if into.is_none() {
                            self.pause_view(id);
                            self.select_view(id, true);
                            return;
                        }
                    }
                    self.change(Panel::Page);
                    self.send(Request::Reader(into, self.prefs.reading));
                }
            }
            Appearance
                if self.tabs.current().is_some_and(|t| {
                    t.status == Status::Ready && t.current().reader_scroll.is_some()
                }) =>
            {
                self.change(Panel::Appearance);
            }
            SetReading(next) if self.panel == Panel::Appearance && next != self.prefs.reading => {
                self.prefs.reading = next;
                self.changed_prefs();
                self.invalidate_previews = true;
                // Sleeping readers pick up this preference on Message::Ready.
                if let Some(id) = self.live
                    && let Some(t) = self.tabs.by_id_mut(id)
                    && t.status == Status::Ready
                    && let Some(y) = t.current().reader_scroll
                {
                    t.find = None;
                    self.engine.send(id, Request::Reader(Some(y), next));
                }
            }
            Guide => self.open(address::GUIDE, true),
            Find if E::CAN_FIND => {
                self.editor = Editor::default();
                self.change(Panel::Find);
            }
            Match(dir) if E::CAN_FIND => self.send(Request::Find(self.editor.value.clone(), dir)),
            Zoom(n) if self.can_zoom() => {
                self.change(Panel::Page);
                self.send(Request::Zoom(W / 2, PAGE_H / 2, n as f64 * 0.15));
            }
            AskLogin(save) => self.ask_login(save),
            SkipLogin => {
                if let Some(id) = self.tabs.active() {
                    self.engine.dismiss_proposal(id)
                }
            }
            DismissKeyboard => {
                self.send(Request::Key(3));
                self.keyboard = false;
                self.editor = Editor::default();
                self.sync_focus();
            }
            _ => {}
        }
        self.persist();
    }
}
