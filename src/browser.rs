//! Stateful browser controller. Commands flow out to one specific view, never
//! to "whichever view is active" when a delayed response comes back.
mod commands;
mod input;
mod navigation;
mod passwords;
mod sleep;

use crate::address::{self, Intent, Provider};
use crate::edit::{Editor, Key};
use crate::motion::Glide;
use crate::profile::{Pin, Profile};
use crate::tabs::{Id, Status, TAB_LIMIT, Tabs};
use crate::web::{Engine, Message, Request};
use engine::violet::Rect;

pub const W: i32 = 720;
pub const H: i32 = 1600;
pub const TOP: i32 = 74;
pub const BOTTOM: i32 = 1442;
pub const KEYS_Y: i32 = 1060;
pub const EDIT_BOTTOM: i32 = 940;
pub const PAGE_H: i32 = BOTTOM - TOP;
pub const CARD_STEP: i32 = 422;
pub const LONG_LOAD_MS: u64 = 8_000;
const BLINK_MS: u64 = 540;
pub(crate) const BLOOM_MS: u64 = 900;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repaint {
    #[default]
    Full,
    Toolbar,
    Bloom,
    Caret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Navigation,
    Page,
    Search,
    Menu,
    Deck,
    Tabs,
    Pins,
    Settings,
    Shield,
    Providers,
    Instance,
    Appearance,
    Pin,
    Clear,
    Pause,
    Find,
    Info,
    Link,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Master,
    Ads,
    Trackers,
    Redirects,
    CleanLinks,
    Cosmetic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pref {
    Motion,
    Solid,
    Larger,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SiteLink(usize),
    Idle,
    Page,
    Dismiss,
    Home,
    InstallFlower,
    Back,
    Forward,
    Reload,
    New,
    Edit,
    SelectAddress,
    Caret(usize),
    Menu,
    ToggleEngine,
    Deck,
    Center(usize),
    Pick(Id),
    Close(Id),
    Undo,
    List,
    Pins,
    OpenPin(String),
    OpenLink,
    Remove(String),
    Save,
    ConfirmPin,
    ToggleDownload,
    Clear,
    ConfirmClear,
    Settings,
    Shield,
    ToggleProtection(Filter),
    ToggleSite(String),
    Pref(Pref),
    Providers,
    Provider(Provider),
    ForgetInstance,
    InstanceDirectory,
    Key(Key),
    ConfirmPause,
    Copy,
    Info,
    Reader,
    Appearance,
    SetReading(crate::reading::Reading),
    Guide,
    Find,
    Match(i32),
    Zoom(i32),
    AskLogin(bool),
    SkipLogin,
    DismissKeyboard,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub rect: Rect,
    pub index: usize,
}
#[derive(Default)]
pub struct Hits {
    pub actions: Vec<Action>,
    pub targets: Vec<Target>,
}
impl Hits {
    pub fn add(&mut self, rect: Rect, action: Action) {
        self.targets.push(Target {
            rect,
            index: self.actions.len(),
        });
        self.actions.push(action);
    }
    pub fn at(&self, x: i32, y: i32) -> Action {
        self.targets
            .iter()
            .rev()
            .find(|t| t.rect.contains(x, y))
            .map_or(Action::Idle, |t| self.actions[t.index].clone())
    }
}
#[derive(Clone, Debug)]
struct Press {
    action: Action,
    start: (i32, i32),
    last: (i32, i32),
    stamp: u64,
    moved: bool,
    dx: f32,
    speed: f32,
    repeat_at: u64,
    repeated: bool,
}
enum Pending {
    New(String, bool),
    Offline(String),
    Restore(Id, bool),
    Home,
}

pub struct Browser<E: Engine> {
    #[cfg(feature = "media")]
    pub(crate) player: Option<crate::media::Player>,
    pub tabs: Tabs,
    handoff: Option<passwords::Handoff>,
    recent_account: Option<passwords::Account>,
    advertise_until: Option<u64>,
    pub engine: E,
    pub prefs: Profile,
    pub panel: Panel,
    pub editor: Editor,
    pub now: u64,
    pub focused: bool,
    pub home: bool,
    pub install_flower: bool,
    pub dirty: bool,
    pub(crate) repaint: Repaint,
    pub save: bool,
    pub toast: Option<(String, u64)>,
    pub sheet: Glide,
    pub slide: Glide,
    pub deck: usize,
    pub list_y: i32,
    pub list_max: i32,
    pub hits: Hits,
    pub recent_pin: Option<Pin>,
    library: Option<crate::library::Library>,
    pub download: bool,
    pub download_slide: Glide,
    pub link_target: Option<String>,
    pub site_links: Option<crate::web::SiteLinks>,
    pub paused: Option<Id>,
    pub query_new: bool,
    pub keyboard: bool,
    pub clipboard: Option<String>,
    pub invalidate_previews: bool,
    pub held: Option<Action>,
    pub cursor_blink: u64,
    pub(crate) opening: bool,
    pub last_scroll: u64,
    return_to: Panel,
    choose_from: Panel,
    saved_editor: Option<Editor>,
    pending: Option<Pending>,
    inspecting: Option<(Id, u64)>,
    live: Option<Id>,
    press: Option<Press>,
    focus: Option<(Id, i32)>,
    visible: Option<Id>,
    velocity: f32,
    tick: u64,
    last_page_work: u64,
    inbox: Vec<(Id, Message)>,
}

impl<E: Engine> Browser<E> {
    pub fn new(mut engine: E, prefs: Profile) -> Self {
        engine.set_allowed_sites(&prefs.allowed_sites);
        engine.set_protection(prefs.protection);
        let reduced = prefs.reduced_motion;
        Self {
            tabs: Tabs::default(),
            engine,
            prefs,
            panel: Panel::Search,
            editor: Editor::default(),
            now: 0,
            focused: true,
            handoff: None,
            recent_account: None,
            advertise_until: cfg!(violet_guest).then_some(4000),
            home: false,
            install_flower: false,
            dirty: true,
            repaint: Repaint::Full,
            save: false,
            toast: None,
            // Leave the keyboard ready and stationary as the flower assembles.
            sheet: Glide::fixed(1.),
            slide: Glide::default(),
            deck: 0,
            list_y: 0,
            list_max: 0,
            hits: Hits::default(),
            recent_pin: None,
            library: None,
            download: false,
            download_slide: Glide::default(),
            link_target: None,
            site_links: None,
            paused: None,
            query_new: true,
            keyboard: false,
            clipboard: None,
            invalidate_previews: true,
            held: None,
            cursor_blink: 0,
            opening: !reduced,
            last_scroll: 0,
            return_to: Panel::Page,
            choose_from: Panel::Page,
            saved_editor: None,
            pending: None,
            inspecting: None,
            #[cfg(feature = "media")]
            player: None,
            live: None,
            press: None,
            focus: None,
            visible: None,
            velocity: 0.,
            tick: 0,
            last_page_work: 0,
            inbox: vec![],
        }
    }
    pub fn viewport(&self) -> Rect {
        Rect::new(0, TOP, W, if self.keyboard { EDIT_BOTTOM } else { BOTTOM })
    }
    pub fn on_target(&self, id: Id) -> bool {
        self.focused && self.tabs.active() == Some(id)
    }
    pub fn alert(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), self.now + 2400));
        self.dirty = true;
    }
    fn change(&mut self, next: Panel) {
        self.opening = false;
        if next != Panel::Navigation {
            self.site_links = None;
        }
        if self.panel == Panel::Instance && next != Panel::Instance {
            self.editor = self.saved_editor.take().unwrap_or_default();
        }
        self.inspecting = None;
        if next != Panel::Link {
            self.link_target = None;
        }
        if self.panel == Panel::Find && next != Panel::Find {
            self.send(Request::Find(String::new(), 0));
        }
        self.keyboard = false;
        self.panel = next;
        self.velocity = 0.;
        self.held = None;
        self.press = None;
        self.list_y = 0;
        self.list_max = 0;
        self.hits = Hits::default();
        self.dirty = true;
        self.cursor_blink = self.now;
        let duration = match next {
            Panel::Deck => 260,
            Panel::Page => 0,
            Panel::Search => 160,
            _ => 200,
        };
        self.sheet = Glide::between(0., 1., self.now, duration, self.prefs.reduced_motion);
        self.sync_focus();
    }
    pub(crate) fn expanding_tab(&self) -> bool {
        self.panel == Panel::Page && !self.keyboard && self.sheet.moving(self.now)
    }
    pub fn with_library(engine: E, mut library: crate::library::Library) -> Self {
        let mut app = Self::new(engine, library.profile().clone());
        if library.recover().is_err() {
            app.alert("Couldn’t finish library cleanup");
        }
        app.library = Some(library);
        app
    }
    pub fn can_download(&self) -> bool {
        self.tabs.current().is_some_and(|t| {
            t.status == Status::Ready
                && self.engine.reader_available(t.id)
                && self.recent_pin.as_ref().is_some_and(|p| p.url == t.url())
        })
    }
    fn persist(&mut self) {
        if self.save
            && let Some(library) = &mut self.library
        {
            self.save = false;
            if library.save(&self.prefs).is_err() {
                let committed = library.profile().clone();
                let cleanup = committed == self.prefs;
                self.prefs = committed;
                self.engine.set_allowed_sites(&self.prefs.allowed_sites);
                self.engine.set_protection(self.prefs.protection);
                self.alert(if cleanup {
                    "Saved · Cleanup incomplete"
                } else {
                    "Changes couldn’t be saved"
                });
            }
        }
    }
    fn changed_prefs(&mut self) {
        self.save = true;
        self.dirty = true;
        if self.prefs.reduced_motion {
            self.slide = Glide::fixed(self.deck as f32);
            self.sheet = Glide::fixed(1.);
            self.velocity = 0.;
        }
    }
    /// Focus does not move with the deck cursor. Only selecting commits it.
    fn sync_focus(&mut self) {
        // A page is still visible under a search or Find sheet. Background
        // tabs and the deck only need their last frame.
        let visible = self.tabs.active().filter(|id| {
            self.live == Some(*id)
                && self.focused
                && !matches!(self.panel, Panel::Deck | Panel::Tabs)
        });
        if self.visible != visible {
            if let Some(id) = self.visible {
                self.engine.send(id, Request::Visible(false));
            }
            if let Some(id) = visible {
                self.engine.send(id, Request::Visible(true));
            }
            self.visible = visible;
        }
        let desired = self
            .tabs
            .active()
            .filter(|id| self.live == Some(*id) && self.focused && self.panel == Panel::Page)
            .map(|id| (id, self.viewport().height()));
        if desired == self.focus {
            return;
        }
        if let Some((id, _)) = self.focus
            && desired.map(|v| v.0) != Some(id)
        {
            self.engine.send(id, Request::Focus(false));
        }
        if let Some((id, h)) = desired {
            self.engine.send(id, Request::Resize(h));
            if self.focus.map(|v| v.0) != Some(id) {
                self.engine.send(id, Request::Focus(true));
            }
        }
        self.focus = desired;
    }
    pub fn focus_changed(&mut self, on: bool) {
        if !on {
            self.focus_lost(false);
        } else if !self.focused {
            self.focused = true;
            self.resume_login();
            self.home = false;
            if let Some(tab) = self.tabs.current()
                && tab.status == Status::Paused
            {
                self.switch(tab.id);
            } else {
                self.sync_focus();
            }
            self.dirty = true;
        }
    }

    pub fn focus_lost(&mut self, covered: bool) {
        let had_focus = std::mem::take(&mut self.focused);
        if had_focus {
            #[cfg(feature = "media")]
            {
                self.player = None;
            }
            self.keyboard = false;
            self.clipboard = None;
            self.saved_editor = None;
            self.editor = Editor::default();
            self.pending = None;
            self.recent_pin = None;
            self.paused = None;
            self.tabs.closed = None;
            self.toast = None;
            self.change(Panel::Page);
            self.invalidate_previews = true;
        }
        // A VioletOS permission prompt can cover a pending network request.
        // Cancelling and restarting it on approval would issue it twice.
        // If the app then actually leaves the foreground, unload it as usual.
        if !covered
            && self.handoff.is_none()
            && let Some(id) = self.live
            && !self.tabs.by_id(id).is_some_and(|tab| tab.protected_input)
        {
            self.pause_view(id);
        } else if !had_focus {
            return;
        }
        self.engine.trim();
    }
    pub fn low_memory(&mut self) {
        if self.expanding_tab() {
            self.sheet = Glide::fixed(1.);
        }
        #[cfg(feature = "media")]
        {
            self.player = None;
        }
        self.invalidate_previews = true;
        self.engine.trim();
        self.dirty = true;
    }
    fn send(&mut self, r: Request) {
        if let Some(id) = self.tabs.active()
            && self.live == Some(id)
        {
            if matches!(r, Request::Text(_) | Request::Key(1))
                && let Some(tab) = self.tabs.by_id_mut(id)
            {
                tab.protected_input = true;
            }
            self.last_page_work = self.now;
            self.engine.send(id, r);
        }
    }
    pub fn receive(&mut self, id: Id, msg: Message) {
        if self.live != Some(id) {
            return;
        }
        let active = self.on_target(id);
        let Some(t) = self.tabs.by_id_mut(id) else {
            return;
        };
        if active {
            self.dirty = true;
            if matches!(
                &msg,
                Message::Started | Message::Location(_) | Message::Error(_)
            ) {
                self.inspecting = None;
            }
        }
        match msg {
            Message::Article(url, source) => {
                if !t.script
                    || t.status != Status::Ready
                    || (!url.is_empty() && address::validated(&url).as_deref() != Some(t.url()))
                {
                    return;
                }
                self.engine.script_article(id, url, source);
                if let Some(y) = t.current().reader_scroll {
                    if self.engine.reader_available(id) {
                        self.engine
                            .send(id, Request::Reader(Some(y), self.prefs.reading));
                    } else {
                        t.set_reader(None);
                    }
                }
            }
            Message::ScriptPage(url) => self.use_scripts(id, url),
            Message::Started => {
                self.engine.script_article(id, String::new(), None);
                if t.status != Status::Stopped {
                    t.start(self.now);
                }
            }
            Message::Location(url) => {
                // Stop cancels loading. A partially loaded document can still
                // navigate, so always show a changed committed destination.
                let Some(url) = address::validated(&url) else {
                    t.status = Status::Failed("Unsupported destination");
                    return;
                };
                if url != t.url() {
                    self.engine.script_article(id, String::new(), None);
                }
                t.commit_location(url);
            }
            Message::Title(s) => t.set_title(&s),
            Message::Ready => {
                if t.loading() {
                    t.status = Status::Ready;
                    if let Some(offset) = t.current().reader_scroll {
                        if t.script {
                            self.engine.send(id, Request::InspectArticle);
                        } else if self.engine.reader_available(id) {
                            self.engine
                                .send(id, Request::Reader(Some(offset), self.prefs.reading));
                        } else {
                            t.set_reader(None);
                        }
                    }
                }
            }
            Message::Error(msg) => {
                t.status = Status::Failed(msg);
                t.revision += 1;
                if t.script {
                    // Headless Ladybird can immediately restore a crashed page.
                    // Retire its reply channel before a late Started event can
                    // undo the error and reload the same memory-heavy document.
                    t.history_flags = None;
                    t.find = None;
                    t.protected_input = false;
                    self.discard(id);
                }
                if active {
                    self.keyboard = false;
                    self.sync_focus();
                }
            }
            Message::Keyboard(enabled) => {
                if active && self.panel == Panel::Page && self.keyboard != enabled {
                    self.keyboard = enabled;
                    self.editor = Editor::default();
                    self.sync_focus();
                }
            }
            Message::Notice(msg) => {
                if active && self.panel == Panel::Page {
                    self.alert(msg);
                }
            }
            Message::Damage => {
                t.revision += 1;
                if self.panel == Panel::Deck {
                    self.dirty = true;
                }
            }
            Message::Scroll(y) => t.set_scroll(y),
            Message::SiteMenu(links) => {
                if active && self.panel == Panel::Page && !links.is_empty() {
                    self.keyboard = false;
                    self.site_links = Some(links);
                    self.change(Panel::Navigation);
                }
            }
            Message::Link(url) => {
                if active && self.panel == Panel::Page {
                    self.open(&url, false);
                }
            }
            Message::LinkTarget(url) => {
                if active
                    && self.panel == Panel::Page
                    && self
                        .inspecting
                        .is_some_and(|(tab, until)| tab == id && self.now <= until)
                    && let Some(url) = address::validated(&url)
                    && (address::local(&url).is_none() || address::local(t.url()).is_some())
                {
                    self.link_target = Some(url);
                    self.change(Panel::Link);
                }
            }
            Message::Found(n, total) => t.find = Some((n, total)),
            Message::Icon(icon) => t.icon = icon,
            Message::History(flags) => t.history_flags = Some(flags),
        }
    }

    /// Tick only for active transitions, pending I/O, and renderer events.
    pub fn update(&mut self, now: u64) {
        self.repaint = Repaint::Full;
        let before = self.now;
        self.now = now;
        let dt = self.now.saturating_sub(self.tick).clamp(1, 48) as f32;
        self.tick = now;
        if !self.focused {
            return;
        }
        #[cfg(feature = "media")]
        if let Some(player) = self.player.as_mut() {
            self.dirty |= player.update();
            return;
        }
        self.poll_login();
        let mut inbox = std::mem::take(&mut self.inbox);
        let before_scripts = self.engine.scripts();
        self.engine.pump(&mut inbox);
        self.dirty |= before_scripts != self.engine.scripts();
        if !inbox.is_empty() {
            self.last_page_work = now;
        }
        for (id, msg) in inbox.drain(..) {
            self.receive(id, msg);
        }
        self.inbox = inbox;
        if self.sheet.moving(before)
            || self.slide.moving(before)
            || self.download_slide.moving(before)
        {
            self.dirty = true;
        }
        if self.toast.as_ref().is_some_and(|(_, t)| now >= *t) {
            self.toast = None;
            self.dirty = true;
        }
        if self.tabs.closed.as_ref().is_some_and(|(_, t)| now >= *t) {
            self.tabs.closed = None;
            self.dirty = true;
        }
        if self.panel == Panel::Page
            && let Some(Status::Loading(start)) = self.tabs.current().map(|t| t.status)
        {
            // After the initial motion the progress bar and dots are the
            // only moving parts. Never narrow a real input or page redraw.
            let age = now.saturating_sub(start);
            let was = before.saturating_sub(start);
            if (age >= LONG_LOAD_MS && was < LONG_LOAD_MS)
                || (!self.prefs.reduced_motion && (age < LONG_LOAD_MS || age / 120 != was / 120))
            {
                if was >= LONG_LOAD_MS
                    && !self.dirty
                    && !self.invalidate_previews
                    && !self.keyboard
                    && self.toast.is_none()
                    && self.tabs.closed.is_none()
                    && self.press.is_none()
                    && self.velocity == 0.
                {
                    self.repaint = Repaint::Toolbar;
                }
                self.dirty = true;
            }
        }
        if self.blinking() && self.caret_on(before) != self.caret_on(now) {
            if !self.dirty
                && !self.invalidate_previews
                && self.press.is_none()
                && self.toast.is_none()
                && self.tabs.closed.is_none()
            {
                self.repaint = Repaint::Caret;
            }
            self.dirty = true;
        }
        // Stop on the first interaction and never restart on focus or a new tab.
        // A simultaneous caret blink or real input still gets a complete frame.
        if self.opening {
            self.opening = now < BLOOM_MS
                && self.panel == Panel::Search
                && self.tabs.current().is_none()
                && self.editor.value.is_empty()
                && self.press.is_none()
                && !self.prefs.reduced_motion;
            self.repaint = if self.dirty || self.invalidate_previews || self.toast.is_some() {
                Repaint::Full
            } else {
                Repaint::Bloom
            };
            self.dirty = true;
        }
        if self.velocity.abs() > 0.04 && self.panel == Panel::Page {
            let delta = (self.velocity * dt).round() as i32;
            self.send(Request::Scroll(W / 2, PAGE_H / 2, 0, delta));
            self.velocity *= (-dt / 230.).exp();
            self.dirty = true;
        } else {
            self.velocity = 0.;
        }
        if let Some(p) = &mut self.press
            && !p.moved
            && p.repeat_at <= now
        {
            p.repeated = true;
            if p.action == Action::Page {
                p.repeat_at = u64::MAX;
                let (x, y) = p.start;
                self.inspect_link(x, y);
            } else {
                p.repeat_at = now + 62;
                self.key(Key::Delete);
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.tabs.current().is_some_and(|t| t.loading())
    }
    pub fn live_count(&self) -> usize {
        usize::from(self.live.is_some())
    }
    fn blinking(&self) -> bool {
        matches!(self.panel, Panel::Search | Panel::Find | Panel::Instance)
            && !self.prefs.reduced_motion
            && !self.editor.selected
    }
    pub(crate) fn caret_on(&self, now: u64) -> bool {
        self.prefs.reduced_motion
            || (now.saturating_sub(self.cursor_blink) / BLINK_MS).is_multiple_of(2)
    }
    pub fn delay(&self) -> u64 {
        if !self.focused {
            return 400;
        }
        if self.advertise_until.is_some() || self.handoff.is_some() {
            return 65;
        }
        #[cfg(feature = "media")]
        if let Some(player) = &self.player {
            return player.delay();
        }
        if self.expanding_tab() {
            return 8;
        }
        let delay = if self.sheet.moving(self.now)
            || self.slide.moving(self.now)
            || self.download_slide.moving(self.now)
            || self.velocity != 0.
        {
            16
        } else if self.opening {
            24
        } else if self.press.is_some() || self.busy() {
            32
        } else if self.engine.has_work() {
            // Polling the input device wakes immediately on the next touch.
            // Preserve frame cadence while a page animates, then back off.
            if self.now.saturating_sub(self.last_page_work) < 2_000 {
                32
            } else {
                120
            }
        } else if self.toast.is_some() || self.tabs.closed.is_some() {
            100
        } else {
            1_000
        };
        if self.blinking() {
            delay.min(BLINK_MS - self.now.saturating_sub(self.cursor_blink) % BLINK_MS)
        } else {
            delay
        }
    }
}
