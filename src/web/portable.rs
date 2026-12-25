//! Native VioletOS parser, networking, layout, forms and painting.
pub(super) mod blocking;
mod codecs;
mod images;
mod menus;
mod mobile;
mod passwords;
mod reader;
#[cfg(feature = "full")]
mod scripting;
mod search;
mod sheets;
use reader::Reader;

use super::{Engine, Id, Message, Request};
use crate::{
    address,
    browser::{PAGE_H, W},
};
use engine::violet::{Canvas, Fonts, Rect};
use engine::{
    dom, hydrate, image,
    layout::{self, FieldKind, Item, Layout},
    net::{self, ResourceKind},
    shield::{self, Protection},
    style, url as native,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
};

fn local_html(page: &str) -> Option<&'static str> {
    Some(match page {
        "passwords" => include_str!("../../pages/passwords.html"),
        "guide" => include_str!("../../pages/guide.html"),
        "coast" => include_str!("../../pages/coast.html"),
        "tides" => include_str!("../../pages/tides.html"),
        "night" => include_str!("../../pages/night.html"),
        #[cfg(feature = "full")]
        "check" => include_str!("../../pages/check.html"),
        _ => return None,
    })
}
fn resolve(base: &str, relative: &str) -> Option<String> {
    let local = address::local_file(base);
    let abs = url::Url::parse(local.as_deref().unwrap_or(base))
        .ok()?
        .join(relative)
        .ok()?;
    if local.is_some() {
        address::from_engine(abs.as_str())
    } else {
        let url = native::Url::parse(abs.as_str())?;
        destination(&native::unwrap_redirect_url(url))
    }
}

fn destination(url: &native::Url) -> Option<String> {
    let mut location = url.document();
    if let Some(fragment) = &url.fragment {
        location.push('#');
        location.push_str(fragment);
    }
    address::validated(&location)
}

struct Content {
    menus: Vec<super::SiteLinks>,
    location: String,
    doc: dom::Document,
    computed: Vec<style::Style>,
    use_ui_fonts: bool,
    reader: Option<Reader>,
}

#[cfg(not(violet_guest))]
pub fn fixture_pictures(page: &Layout) -> BTreeMap<String, image::DecodedImage> {
    page.images
        .iter()
        .filter_map(|img| {
            Some((
                img.src.clone(),
                codecs::inline(&img.src, img.rect.width() as u32)?,
            ))
        })
        .collect()
}

#[cfg(not(violet_guest))]
pub fn fixture_layout(html: &str) -> (Layout, Fonts) {
    engine::register_names();
    let mut doc = dom::parse(html);
    mobile::choose_sources(&mut doc);
    mobile::prepare(&mut doc);
    let sheet = sheets::assemble(&doc, &[], |_| Vec::new());
    let mut styles = style::mobile_styles(&mut doc, &sheet, None);
    menus::discover(&mut doc, &mut styles, "https://example.org/");
    mobile::adjust(&doc, &mut styles);
    let fonts = if can_share_ui_fonts(&doc) {
        Fonts::faceplate()
    } else {
        Fonts::regular_and_bold()
    };
    (
        layout::layout_with_vectors(&doc, &styles, &fonts, W, true),
        fonts,
    )
}

/// Both weights of Violet's compact Inter subset are already in use in
/// VioletHue's UI. Use them only for text in their common repertoire. An editable
/// control can receive characters that weren't in the original document.
fn can_share_ui_fonts(doc: &dom::Document) -> bool {
    fn covered(s: &str) -> bool {
        s.is_ascii()
            || s.chars().all(|ch| {
                matches!(ch,
                    '\0'..='\u{7f}' | '\u{a0}'..='\u{ac}' | '\u{ae}'..='ÿ'
                    | 'Œ' | 'œ' | '–' | '—' | '‘' | '’' | '“' | '”' | '•' | '…'
                    | '€' | '™' | '−' | '\u{2009}' | '\u{200b}' | '\u{feff}'
                )
            })
    }
    doc.nodes.iter().all(|node| match &node.kind {
        dom::Kind::Text(s) => covered(s),
        dom::Kind::Element {
            name, attributes, ..
        } => {
            !matches!(name.as_str(), "input" | "textarea" | "select" | "button")
                && attributes
                    .iter()
                    .all(|(key, value)| key != "alt" || covered(value))
        }
        _ => true,
    })
}
type Pictures = BTreeMap<String, image::DecodedImage>;

enum Delivery {
    #[cfg(feature = "full")]
    Script(String),
    Html(Box<Content>),
    Images(Pictures),
    Failure(&'static str),
}
// Only the UI thread can reserve a slot. Each worker either drops it on
// cancellation or hands it to the UI with its result. This also bounds
// queued documents and images while VioletOS has suspended the UI.
#[derive(Default)]
struct Slots<const LIMIT: usize>(Arc<()>);
impl<const LIMIT: usize> Slots<LIMIT> {
    fn claim(&self) -> Option<Arc<()>> {
        // The pool owns one reference in addition to the occupied slots.
        (Arc::strong_count(&self.0) <= LIMIT).then(|| Arc::clone(&self.0))
    }
}
struct DeliveryTo(Id, u64, Delivery, Arc<()>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    Idle,
    Waiting { refresh: bool, automatic: bool },
    Running,
    Images,
}
impl Work {
    fn interactive(self) -> bool {
        matches!(self, Self::Idle | Self::Images)
    }
}

struct Document {
    post: Option<passwords::Post>,
    proposal: Option<(super::LoginTarget, crate::credentials::Login)>,
    lightweight: bool,
    menus: Vec<super::SiteLinks>,
    url: String,
    fonts: Fonts,
    layout: Layout,
    reader: Option<Reader>,
    pictures: images::Window,
    visible: bool,
    y: i32,
    restore_y: i32,
    height: i32,
    input: Option<usize>,
    matches: Vec<Rect>,
    selected: usize,
    work: Work,
    job: Arc<AtomicU64>,
}
impl Drop for Document {
    fn drop(&mut self) {
        self.clear_secrets();
        self.job.store(0, Ordering::Relaxed);
    }
}
impl Document {
    fn display_fonts(&self) -> Fonts {
        self.reader
            .as_ref()
            .and_then(Reader::fonts)
            .unwrap_or_else(|| self.fonts.clone())
    }
    fn scroll(&mut self, to: i32) -> i32 {
        self.y = to.clamp(0, (self.layout.height - self.height).max(0));
        self.layout.place_pinned(self.y, self.height);
        self.y
    }
    fn find(&mut self, s: &str, step: i32) {
        if step == 0 {
            let fonts = self.display_fonts();
            self.matches.clear();
            self.selected = 0;
            let items = &self.layout.items;
            let runs = items.iter().enumerate().filter_map(|(i, item)| match item {
                Item::Text { text, .. } => Some((i, text.as_str())),
                _ => None,
            });
            search::visit(runs, s, |i| {
                if let Item::Text {
                    x,
                    baseline,
                    text,
                    size,
                    bold,
                    ..
                } = &items[i]
                {
                    let f = if *bold {
                        fonts.bold(*size)
                    } else {
                        fonts.regular(*size)
                    };
                    self.matches.push(Rect::new(
                        *x,
                        baseline - f.ascent(),
                        x + f.width(text),
                        baseline - f.descent(),
                    ));
                }
            });
        } else if !self.matches.is_empty() {
            self.selected =
                (self.selected as i32 + step).rem_euclid(self.matches.len() as i32) as usize;
        }
        if let Some(hit) = self.matches.get(self.selected) {
            self.scroll(hit.y0 - 170);
        }
    }
}

/// The native browser can read article data embedded in some script-only
/// shells. The generated document has its own styles. Never contact a remote
/// renderer or execute the source scripts.
#[cfg(test)]
fn parse_page(html: &str, site: Option<&native::Url>) -> (dom::Document, bool) {
    engine::register_names();
    prepare_page(html, site, dom::parse(html))
}

fn prepare_page(
    html: &str,
    site: Option<&native::Url>,
    raw: dom::Document,
) -> (dom::Document, bool) {
    let Some(url) = site else {
        return (raw, false);
    };
    if let Some(local) = hydrate::try_hydrate_youtube(url, html) {
        drop(raw);
        return (dom::parse(&local), false);
    }
    if let Some(local) = hydrate::try_hydrate_spa_fallback(url, html, &raw) {
        drop(raw);
        return (dom::parse(&local), false);
    }
    (raw, true)
}

use sheets::linked_styles;

fn as_document(text: String, content_type: &str) -> String {
    if !content_type.starts_with("text/") || content_type.contains("html") {
        return text;
    }
    let mut html = String::with_capacity(text.len() + 11);
    html.push_str("<pre>");
    for c in text.chars() {
        match c {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            _ => html.push(c),
        }
    }
    html.push_str("</pre>");
    html
}

fn page_policy(policy: Protection, allowed: &[String], url: &str) -> Protection {
    if allowed.is_empty() {
        return policy;
    }
    address::site(url).map_or(policy, |host| policy.for_host(&host, allowed))
}

#[cfg(feature = "full")]
pub(super) fn extract_script_article(
    url: &str,
    html: &str,
    policy: Protection,
    allowed: &[String],
) -> Option<Box<str>> {
    let host = address::site(url)?;
    if html.len() > 512 * 1024 {
        return None;
    }
    let policy = policy.for_host(&host, allowed);
    engine::register_names();
    let mut doc = dom::parse(html);
    if policy.enabled && policy.cosmetic {
        blocking::hide_slots(&mut doc);
    }
    Reader::extract(&doc, html.len()).map(Reader::into_source)
}

fn read(
    post: Option<passwords::Post>,
    url: &str,
    job: &Arc<AtomicU64>,
    n: u64,
    refresh: bool,
    policy: Protection,
    allowed: &[String],
    automatic: bool,
) -> Result<Delivery, &'static str> {
    let (location, html, site) = if let Some(key) = address::local(url) {
        (
            url.to_string(),
            local_html(key).ok_or("Page unavailable")?.to_owned(),
            None,
        )
    } else {
        let base = native::Url::parse(url).ok_or("Check this address")?;
        let response = if let Some(post) = post {
            let target = native::Url::parse(&post.url).ok_or("Invalid form")?;
            let result = net::post_form(&target, &post.fields, Some(job), n)
                .map_err(|_| "Sign-in request failed")?;
            if !(200..300).contains(&result.page.status) || !result.page.url.same_origin(&base) {
                return Err("Sign-in response unavailable");
            }
            result
        } else {
            net::load_for_sites(
                allowed,
                policy,
                &base,
                ResourceKind::Html,
                !refresh,
                None,
                Some(job),
                n,
            )
            .map_err(|error| {
                if error
                    .get_ref()
                    .is_some_and(|inner| inner.is::<shield::Blocked>())
                {
                    shield::BLOCK_MESSAGE
                } else {
                    "Couldn’t reach this site"
                }
            })?
        };
        let page = response.page;
        if response.downgraded {
            return Err("Redirected to unencrypted HTTP");
        }
        if !page.content_type.is_empty()
            && !page.content_type.contains("html")
            && !page.content_type.starts_with("text/")
        {
            return Err("Unsupported document format");
        }
        let location = destination(&page.url).ok_or("Unsupported redirect")?;
        let text = net::decode(&page.body, &page.content_type);
        drop(page.body);
        let html = as_document(text, &page.content_type);
        (location, html, Some(page.url))
    };
    if job.load(Ordering::Relaxed) != n {
        return Err("Stopped");
    }
    let policy = page_policy(policy, allowed, &location);
    let size = html.len();
    engine::register_names();
    let raw = dom::parse_with_scripting(&html, automatic);
    #[cfg(feature = "full")]
    if automatic && scripting::needed(&raw) {
        // Never inject the bytes into a synthetic origin. Ladybird must
        // handle the actual navigation, cookies and response policies.
        return Ok(Delivery::Script(location));
    }
    let (mut doc, fetch_styles) = prepare_page(&html, site.as_ref(), raw);
    drop(html);
    if job.load(Ordering::Relaxed) != n {
        return Err("Stopped");
    }
    if policy.enabled && policy.cosmetic && site.is_some() {
        blocking::hide_slots(&mut doc);
    }
    if fetch_styles {
        mobile::choose_sources(&mut doc);
    }
    #[cfg(feature = "media")]
    if let Some(base) = site.as_ref() {
        crate::media::links(&mut doc, base, policy);
    }
    let reader = Reader::extract(&doc, size);
    if fetch_styles {
        mobile::prepare(&mut doc);
    }
    let sheet = if let Some(base) = site.as_ref().filter(|_| fetch_styles) {
        let urls = linked_styles(&doc, base, policy);
        sheets::assemble(&doc, &urls, |batch| {
            net::fetch_filtered(
                policy,
                batch,
                ResourceKind::Stylesheet,
                Some(base),
                Some(job),
                n,
            )
            .items
            .into_iter()
            .map(|resp| {
                resp.page
                    .filter(|p| p.status == 200)
                    .map(|p| net::decode(&p.body, &p.content_type))
            })
            .collect()
        })
    } else {
        style::Sheet::from_document(&doc, &[])
    };
    if job.load(Ordering::Relaxed) != n {
        return Err("Stopped");
    }
    let mut computed = if fetch_styles {
        style::mobile_styles(&mut doc, &sheet, site.as_ref())
    } else {
        style::compute(&doc, &sheet)
    };
    drop(sheet);
    let menus = if fetch_styles {
        menus::discover(&mut doc, &mut computed, &location)
    } else {
        Vec::new()
    };
    if fetch_styles {
        mobile::adjust(&doc, &mut computed);
    }
    Ok(Delivery::Html(Box::new(Content {
        menus,
        location,
        use_ui_fonts: can_share_ui_fonts(&doc),
        reader,
        doc,
        computed,
    })))
}

fn pictures(
    url: &str,
    files: Vec<images::Job>,
    token: &Arc<AtomicU64>,
    seq: u64,
    mut budget: usize,
    policy: Protection,
) -> Pictures {
    let mut out = Pictures::new();
    if address::local(url).is_some() {
        return out;
    }
    let Some(base) = native::Url::parse(url) else {
        return out;
    };
    let jobs: Vec<_> = files
        .into_iter()
        .filter_map(|(path, width)| {
            if path.starts_with("data:image/svg+xml") {
                if let Some(decoded) = codecs::inline(&path, width)
                    && decoded.byte_size() <= budget
                {
                    budget -= decoded.byte_size();
                    out.insert(path, decoded);
                }
                return None;
            }
            if path.starts_with("data:") {
                return None;
            }
            let target = base.join(&path)?;
            if (base.https && !target.https) || target.is_private_or_local_host() {
                return None;
            }
            Some((path, width, target))
        })
        .collect();
    if jobs.is_empty() || seq != token.load(Ordering::Relaxed) {
        return out;
    }
    let urls: Vec<_> = jobs.iter().map(|(_, _, u)| u.clone()).collect();
    let result = net::fetch_filtered(
        policy,
        &urls,
        ResourceKind::Image,
        Some(&base),
        Some(token),
        seq,
    );
    for ((key, width, _), response) in jobs.into_iter().zip(result.items) {
        if seq == token.load(Ordering::Relaxed)
            && let Some(p) = response.page
            && let Some(decoded) = codecs::decode(&p.body, width)
            && decoded.byte_size() <= budget
        {
            budget -= decoded.byte_size();
            out.insert(key, decoded);
        }
    }
    out
}

pub struct Portable {
    #[cfg(feature = "full")]
    scripts: super::ladybird::Scripts,
    protection: Protection,
    allowed: Arc<[String]>,
    #[cfg(feature = "full")]
    article: Option<(Id, String, Reader)>,
    views: BTreeMap<Id, Document>,
    tx: mpsc::SyncSender<DeliveryTo>,
    page_slots: Slots<2>,
    image_slots: Slots<1>,
    rx: mpsc::Receiver<DeliveryTo>,
    queue: Vec<(Id, Message)>,
    serial: u64,
}
impl Default for Portable {
    fn default() -> Self {
        Self::new()
    }
}
impl Portable {
    pub fn new() -> Self {
        // A new foreground request can start while a cancelled transfer
        // unwinds. One visible tab at a time can request a pair of pictures.
        let (tx, rx) = mpsc::sync_channel(3);
        Self {
            protection: Protection::default(),
            allowed: Arc::default(),
            #[cfg(feature = "full")]
            article: None,
            #[cfg(feature = "full")]
            scripts: Default::default(),
            views: BTreeMap::new(),
            tx,
            rx,
            page_slots: Slots::default(),
            image_slots: Slots::default(),
            queue: vec![],
            serial: 0,
        }
    }
    fn load(&mut self, id: Id, url: String, scroll: i32, refresh: bool) {
        let ready = self.scripts() == super::ScriptState::Ready;
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        self.serial += 1;
        let seq = self.serial;
        view.job.store(seq, Ordering::Relaxed);
        view.clear_secrets();
        view.work = Work::Waiting {
            refresh,
            automatic: ready && !view.lightweight,
        };
        view.input = None;
        // Focus and resize can arrive while layout is empty. Keep the saved
        // position separate so clamping to an empty page cannot erase it.
        view.restore_y = scroll;
        view.y = 0;
        view.layout = Layout::default();
        view.menus.clear();
        view.reader = None;
        view.pictures = images::Window::default();
        view.matches.clear();
        view.url = url;
        // A link can arrive while the UI is already draining this frame's
        // messages. Start it now if possible, before the next input poll.
        self.start_pages();
    }

    fn start_pages(&mut self) {
        // Keep only the latest destination per tab. Replacing an address
        // while both workers are occupied allocates no additional stack.
        for want_visible in [true, false] {
            for (&id, view) in &mut self.views {
                let Work::Waiting { refresh, automatic } = view.work else {
                    continue;
                };
                if view.visible != want_visible {
                    continue;
                }
                let Some(slot) = self.page_slots.claim() else {
                    return;
                };
                let post = view.post.take();
                // A POST replaces the current document, including any image
                // requests still running for its original layout.
                if post.is_some() {
                    self.serial += 1;
                    view.job.store(self.serial, Ordering::Relaxed);
                }
                let url = view.url.clone();
                let policy = self.protection;
                let allowed = self.allowed.clone();
                let (token, tx) = (view.job.clone(), self.tx.clone());
                let seq = token.load(Ordering::Relaxed);
                let result = std::thread::Builder::new()
                    .stack_size(4 << 20)
                    .spawn(move || {
                        if token.load(Ordering::Relaxed) != seq {
                            return;
                        }
                        let delivery = read(
                            post, &url, &token, seq, refresh, policy, &allowed, automatic,
                        )
                        .unwrap_or_else(Delivery::Failure);
                        if token.load(Ordering::Relaxed) == seq {
                            let _ = tx.send(DeliveryTo(id, seq, delivery, slot));
                        }
                    });
                if result.is_ok() {
                    view.work = Work::Running;
                } else {
                    view.work = Work::Idle;
                    self.queue
                        .push((id, Message::Error("Couldn’t start the page worker")));
                }
            }
        }
    }
    fn receive(&mut self, delivery: DeliveryTo) {
        let DeliveryTo(id, seq, result, _slot) = delivery;
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        if view.job.load(Ordering::Relaxed) != seq {
            return;
        }
        if view.post.is_some() && matches!(result, Delivery::Images(_)) {
            return;
        }
        view.work = Work::Idle;
        match result {
            #[cfg(feature = "full")]
            Delivery::Script(url) => self.queue.push((id, Message::ScriptPage(url))),
            Delivery::Failure(e) => {
                view.clear_secrets();
                self.queue.push((id, Message::Error(e)))
            }
            Delivery::Html(data) => {
                let Content {
                    menus,
                    location,
                    doc,
                    computed,
                    use_ui_fonts,
                    reader,
                } = *data;
                view.reader = reader;
                view.menus = menus;
                let title = doc.title();
                view.fonts = if use_ui_fonts {
                    Fonts::faceplate()
                } else {
                    Fonts::regular_and_bold()
                };
                let proposal = view.proposal.take();
                view.clear_secrets();
                view.proposal = proposal;
                view.layout = layout::layout_with_vectors(&doc, &computed, &view.fonts, W, true);
                let saved = std::mem::take(&mut view.restore_y);
                let y = if saved > 0 && view.url == location {
                    saved
                } else {
                    location
                        .split_once('#')
                        .and_then(|(_, fragment)| view.layout.anchors.get(fragment))
                        .copied()
                        .unwrap_or(0)
                };
                view.pictures = images::Window::on_page(
                    &location,
                    page_policy(self.protection, &self.allowed, &location),
                );
                view.url = location.clone();
                view.scroll(y);
                self.queue.extend([
                    (id, Message::Location(location)),
                    (id, Message::Title(title)),
                    (id, Message::Scroll(view.y)),
                    (id, Message::Damage),
                    (id, Message::Ready),
                ]);
            }
            Delivery::Images(photos) => {
                if view.pictures.insert(photos) {
                    view.pictures.fit_images(&mut view.layout);
                    self.queue.push((id, Message::Damage));
                }
            }
        }
    }

    fn fetch_images(&mut self) {
        for (&id, view) in &mut self.views {
            let seq = view.job.load(Ordering::Relaxed);
            if view.work != Work::Idle || !view.visible || seq == 0 || view.layout.images.is_empty()
            {
                continue;
            }
            let Some(slot) = self.image_slots.claim() else {
                return;
            };
            let files = view
                .pictures
                .batch(&view.layout.images, view.y, view.height);
            if files.is_empty() {
                continue;
            }
            let (token, tx) = (view.job.clone(), self.tx.clone());
            let location = view.url.clone();
            let budget = view.pictures.budget();
            let policy = page_policy(self.protection, &self.allowed, &location);
            if std::thread::Builder::new()
                .stack_size(3 << 20)
                .spawn(move || {
                    let photos = pictures(&location, files, &token, seq, budget, policy);
                    if token.load(Ordering::Relaxed) == seq {
                        let _ = tx.send(DeliveryTo(id, seq, Delivery::Images(photos), slot));
                    }
                })
                .is_ok()
            {
                view.work = Work::Images;
            }
        }
    }
}

impl Engine for Portable {
    fn login(&self, id: Id) -> Option<(super::LoginTarget, bool)> {
        self.active_login(id)
    }
    fn login_name(&self, id: Id, t: &super::LoginTarget) -> Option<String> {
        let d = self.views.get(&id)?;
        if let Some((key, login)) = &d.proposal
            && key == t
        {
            return Some(login.username.clone());
        }
        (d.login_target(t.password).as_ref() == Some(t))
            .then(|| d.layout.forms[t.username].value.clone())
    }
    fn proposal(&self, id: Id) -> Option<&super::LoginTarget> {
        self.offer_login(id)
    }
    fn dismiss_proposal(&mut self, id: Id) {
        if let Some(d) = self.views.get_mut(&id) {
            d.proposal = None
        }
    }
    fn fill(&mut self, id: Id, t: &super::LoginTarget, l: &crate::credentials::Login) -> bool {
        self.fill_login(id, t, l)
    }
    fn save_login(
        &self,
        id: Id,
        t: &super::LoginTarget,
    ) -> std::io::Result<crate::credentials::Ticket> {
        self.save_login_inner(id, t)
    }

    fn set_lightweight(&mut self, id: Id, on: bool) {
        if let Some(v) = self.views.get_mut(&id) {
            v.lightweight = on;
        }
    }
    fn set_allowed_sites(&mut self, sites: &[String]) {
        self.allowed = sites.into();
        self.set_protection(self.protection);
    }
    fn set_protection(&mut self, policy: Protection) {
        #[cfg(feature = "full")]
        {
            self.article = None;
            self.scripts.configure(policy, &self.allowed);
        }
        self.protection = policy;
        for view in self.views.values_mut() {
            view.pictures
                .set_protection(page_policy(policy, &self.allowed, &view.url));
        }
    }
    fn blocked_count(&self) -> u64 {
        net::blocked_count()
    }
    #[cfg(feature = "full")]
    const FULL: bool = true;
    #[cfg(feature = "full")]
    fn preload(&mut self) {
        self.scripts.start();
    }
    #[cfg(feature = "full")]
    fn scripts(&self) -> super::ScriptState {
        self.scripts.state
    }
    #[cfg(feature = "full")]
    fn create_script(&mut self, id: Id, h: i32) -> bool {
        self.views.is_empty() && self.scripts.open(id, h)
    }
    #[cfg(feature = "full")]
    fn pause(&mut self, id: Id) {
        if self.scripts.owns(id) {
            self.article = None;
            self.scripts.remove(id, true);
        } else {
            self.close(id);
        }
    }
    const NAME: &'static str = if Self::FULL {
        "Violet parser + Ladybird LibJS"
    } else {
        "Violet parser · No JavaScript"
    };
    const OPAQUE_FRAME: bool = true;
    const CAN_FIND: bool = true;
    const CAN_ZOOM: bool = cfg!(feature = "full");
    #[cfg(feature = "full")]
    fn script_article(&mut self, id: Id, url: String, source: Option<Box<str>>) {
        if self.scripts.owns(id) {
            self.article = source.map(|s| (id, url, Reader::offline(s)));
        }
    }
    fn reader_available(&self, id: Id) -> bool {
        #[cfg(feature = "full")]
        if self.article.as_ref().is_some_and(|a| a.0 == id) {
            return true;
        }
        self.views.get(&id).is_some_and(|v| v.reader.is_some())
    }
    fn article(&self, id: Id) -> Option<Box<str>> {
        #[cfg(feature = "full")]
        if let Some((_, _, reader)) = self.article.as_ref().filter(|a| a.0 == id) {
            return Some(reader.snapshot());
        }
        Some(self.views.get(&id)?.reader.as_ref()?.snapshot())
    }
    fn reading_progress(&self, id: Id) -> f32 {
        let Some(v) = self.views.get(&id) else {
            return 0.0;
        };
        let travel = v.layout.height - v.height;
        if travel <= 0 {
            1.0
        } else {
            v.y as f32 / travel as f32
        }
    }
    fn jump(&mut self, id: Id, url: &str, saved: Option<i32>) -> Option<i32> {
        let view = self.views.get_mut(&id)?;
        let (base, fragment) = url.split_once('#').unwrap_or((url, ""));
        let current = view
            .url
            .split_once('#')
            .map_or(view.url.as_str(), |pair| pair.0);
        // Do not mistake a changed query string for a local anchor.
        if base != current
            || view.reader.as_ref().and_then(Reader::page_y).is_some()
            || (saved.is_none() && !url.contains('#'))
        {
            return None;
        }
        let y = saved.unwrap_or_else(|| {
            if fragment.is_empty() {
                0
            } else {
                view.layout.anchors.get(fragment).copied().unwrap_or(view.y)
            }
        });
        view.input = None;
        view.matches.clear();
        view.url.clear();
        view.url.push_str(url);
        Some(view.scroll(y))
    }
    fn create(&mut self, id: Id, height: i32) -> bool {
        #[cfg(feature = "full")]
        if self.scripts.has_view() {
            return false;
        }
        if !self.views.is_empty() {
            return false;
        }
        self.views.insert(
            id,
            Document {
                post: None,
                proposal: None,
                lightweight: false,
                url: String::new(),
                fonts: Fonts::faceplate(),
                layout: Layout::default(),
                menus: vec![],
                reader: None,
                pictures: images::Window::default(),
                visible: true,
                y: 0,
                restore_y: 0,
                height,
                input: None,
                matches: vec![],
                selected: 0,
                work: Work::Idle,
                job: Arc::new(AtomicU64::new(0)),
            },
        );
        true
    }
    fn send(&mut self, id: Id, r: Request) {
        #[cfg(feature = "full")]
        if self.scripts.owns(id) {
            if let Request::Reader(Some(_), _) = &r {
                let Some((_, url, reader)) = self.article.take() else {
                    return;
                };
                self.scripts.remove(id, true);
                if !self.create(id, PAGE_H) {
                    return;
                }
                self.serial += 1;
                let view = self.views.get_mut(&id).unwrap();
                view.job.store(self.serial, Ordering::Relaxed);
                view.pictures = images::Window::on_page(
                    &url,
                    page_policy(self.protection, &self.allowed, &url),
                );
                view.reader = Some(reader);
                view.url = url;
            } else {
                self.scripts.send(r);
                return;
            }
        }
        let Some(v) = self.views.get_mut(&id) else {
            return;
        };
        match r {
            Request::Offline(url, source) => {
                // Zero cancels previous work and excludes this view from image fetches.
                v.job.store(0, Ordering::Relaxed);
                v.work = Work::Idle;
                v.input = None;
                v.y = 0;
                v.restore_y = 0;
                v.layout = Layout::default();
                v.menus.clear();
                v.pictures = images::Window::default();
                v.matches.clear();
                v.url = url;
                v.reader = Some(Reader::offline(source));
                self.queue.retain(|(key, _)| *key != id);
                self.queue.push((id, Message::Ready));
            }
            Request::Load(url, y) | Request::Traverse(_, url, y) => self.load(id, url, y, false),
            Request::Reload => {
                let (url, y) = (
                    v.url.clone(),
                    v.reader.as_ref().and_then(Reader::page_y).unwrap_or(v.y),
                );
                self.load(id, url, y, true);
            }
            Request::Stop => {
                v.clear_secrets();
                v.job.store(0, Ordering::Relaxed);
                v.work = Work::Idle;
            }
            Request::Resize(h) => {
                v.height = h;
                v.scroll(v.y);
            }
            Request::Scroll(_, _, _, dy) => {
                let y = v.scroll(v.y.saturating_add(dy));
                self.queue.push((id, Message::Scroll(y)));
            }
            Request::Reader(to, settings) => {
                if let Some(reader) = &mut v.reader {
                    let y = reader.switch(&mut v.layout, v.y, to, settings);
                    v.input = None;
                    v.matches.clear();
                    v.selected = 0;
                    let y = v.scroll(y);
                    v.pictures.relayout(&v.layout.images, y, v.height);
                    v.pictures.fit_images(&mut v.layout);
                    self.queue.push((id, Message::Scroll(y)));
                    self.queue.push((id, Message::Damage));
                }
            }
            Request::Find(q, step) => {
                v.find(&q, step);
                let count = v.matches.len();
                self.queue.push((
                    id,
                    Message::Found(if count == 0 { 0 } else { v.selected + 1 }, count),
                ));
                self.queue.push((id, Message::Scroll(v.y)));
            }
            Request::InspectLink(x, y) => {
                if let Some((_, href)) = v.layout.hit_link(x, y + v.y)
                    && let Some(next) = resolve(&v.url, href)
                {
                    self.queue.push((id, Message::LinkTarget(next)));
                }
            }
            Request::Tap(x, y) => {
                if v.work.interactive() {
                    v.proposal = None;
                }
                let y = y + v.y;
                v.input = None;
                if let Some(links) = v.layout.menu_at(x, y).and_then(|i| v.menus.get(i)) {
                    self.queue.push((id, Message::SiteMenu(links.clone())));
                } else if let Some((_, href)) = v.layout.hit_link(x, y) {
                    if let Some(next) = resolve(&v.url, href) {
                        self.queue.push((id, Message::Link(next)));
                    } else {
                        self.queue.push((id, Message::Notice("Unsupported link")));
                    }
                } else if let Some((i, form)) = v
                    .layout
                    .forms
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.rect.contains(x, y))
                {
                    match form.kind {
                        FieldKind::Text
                        | FieldKind::Textarea
                        | FieldKind::Search
                        | FieldKind::Password => {
                            v.input = Some(i);
                            let y = form.rect.y0 - v.height.min(PAGE_H / 2) / 2;
                            if form.rect.y1 - v.y > 750 {
                                v.scroll(y);
                            }
                        }
                        FieldKind::Submit => self.queue.push((id, form_action(v, i))),
                        _ => self
                            .queue
                            .push((id, Message::Notice("Unsupported form control"))),
                    }
                }
                self.queue.push((id, Message::Keyboard(v.input.is_some())));
            }
            Request::Key(k) => {
                if let Some(i) = v.input {
                    match k {
                        1 => {
                            v.layout.forms[i].value.pop();
                        }
                        2 => self.queue.push((id, form_action(v, i))),
                        3 => {
                            v.input = None;
                            self.queue.push((id, Message::Keyboard(false)));
                        }
                        4 => {
                            v.input = v
                                .layout
                                .forms
                                .iter()
                                .enumerate()
                                .skip(i + 1)
                                .find(|(_, f)| {
                                    matches!(
                                        f.kind,
                                        FieldKind::Text
                                            | FieldKind::Textarea
                                            | FieldKind::Search
                                            | FieldKind::Password
                                    )
                                })
                                .map(|(i, _)| i);
                            self.queue.push((id, Message::Keyboard(v.input.is_some())));
                        }
                        _ => {}
                    }
                }
            }
            Request::Text(s) => {
                if let Some(i) = v.input {
                    let value = &mut v.layout.forms[i].value;
                    if value.len() + s.len() <= 1024 {
                        value.push_str(&s);
                    }
                }
            }
            Request::Focus(false) => v.input = None,
            Request::Visible(visible) => v.visible = visible,
            _ => {}
        }
    }
    fn pump(&mut self, out: &mut Vec<(Id, Message)>) {
        #[cfg(feature = "full")]
        self.scripts.pump(out);
        while let Ok(item) = self.rx.try_recv() {
            self.receive(item);
        }
        self.start_pages();
        self.fetch_images();
        out.append(&mut self.queue);
    }
    fn close(&mut self, id: Id) {
        #[cfg(feature = "full")]
        {
            if self.scripts.owns(id) {
                self.article = None;
            }
            self.scripts.remove(id, false);
        }
        if self.views.remove(&id).is_some() {
            // The last layout may already be waiting on this queue. Disconnect
            // its producers so late deliveries cannot sit in a suspended app.
            (self.tx, self.rx) = mpsc::sync_channel(3);
        }
        self.queue.retain(|(key, _)| *key != id);
    }
    fn trim(&mut self) {
        #[cfg(feature = "full")]
        self.scripts.trim();
        net::clear_cache();
        for view in self.views.values_mut().filter(|v| !v.visible) {
            view.pictures = images::Window::on_page(
                &view.url,
                page_policy(self.protection, &self.allowed, &view.url),
            );
        }
    }
    fn has_work(&self) -> bool {
        #[cfg(feature = "full")]
        if self.scripts.active() {
            return true;
        }
        self.views.values().any(|v| v.work != Work::Idle)
    }
    fn paint(&self, id: Id, c: &mut Canvas, r: Rect) -> bool {
        #[cfg(feature = "full")]
        if self.scripts.owns(id) {
            return self.scripts.paint(c, r);
        }
        let Some(v) = self.views.get(&id) else {
            return false;
        };
        if v.layout.items.is_empty() && v.work != Work::Idle {
            return false;
        }
        let clip = c.clip();
        let visible = r.intersect(clip);
        c.set_clip(visible);
        c.fill(r, v.layout.background);
        let dots;
        let focused = if let Some(i) = v.input {
            let f = &v.layout.forms[i];
            let shown = if f.kind == FieldKind::Password {
                dots = "•".repeat(f.value.chars().count().min(36));
                &dots
            } else {
                &f.value
            };
            Some((i, shown.as_str()))
        } else {
            None
        };
        layout::paint_page(
            c,
            &v.display_fonts(),
            &v.layout,
            |key| {
                v.pictures
                    .get(key)
                    .map(|img| (img.width, img.height, img.pixels.as_slice()))
            },
            focused,
            r.y0 - v.y,
            v.y + visible.y0 - r.y0,
            v.y + visible.y1 - r.y0,
        );
        // Ladybird's native layout paints only the focused value. Repaint
        // inactive edited controls too, without putting secrets into text runs.
        for (i, f) in v.layout.forms.iter().enumerate() {
            if Some(i) == v.input
                || f.value.is_empty()
                || !matches!(f.kind, FieldKind::Text | FieldKind::Password)
            {
                continue;
            }
            let b = f.rect.offset(0, r.y0 - v.y).inset(5);
            let region = b.intersect(visible);
            if region.width() <= 0 || region.height() <= 0 {
                continue;
            }
            c.set_clip(region);
            c.fill(b, 0xffffffff);
            let face = v.fonts.regular(26.);
            let masked;
            let label = if f.kind == FieldKind::Password {
                masked = "•".repeat(f.value.chars().count().min(36));
                &masked
            } else {
                &f.value
            };
            face.draw(
                c,
                label,
                b.x0 + 8,
                b.y0 + (b.height() + face.ascent() - face.descent()) / 2,
                0xff171525,
            );
        }
        c.set_clip(visible);
        if let Some(hit) = v.matches.get(v.selected) {
            c.round_rect_alpha(hit.offset(0, r.y0 - v.y).inset(-4), 7., 0xff9362ff, 0.34);
        }
        c.set_clip(clip);
        true
    }
}
fn form_action(v: &mut Document, index: usize) -> Message {
    if let Some(msg) = v.submit(index) {
        return msg;
    }
    let form = &v.layout.forms[index];
    if form.form_method.eq_ignore_ascii_case("post")
        || v.layout
            .forms
            .iter()
            .any(|f| f.form_id == form.form_id && f.kind == FieldKind::Password)
    {
        return Message::Notice("Use a same-site HTTPS sign-in form");
    }
    let Some(base) = native::Url::parse(&v.url) else {
        return Message::Notice("Local form unavailable");
    };
    let mut fields = form.hidden_inputs.clone();
    fields.extend(
        v.layout
            .forms
            .iter()
            .filter(|f| {
                f.form_id == form.form_id
                    && !f.name.is_empty()
                    && matches!(
                        f.kind,
                        FieldKind::Search | FieldKind::Text | FieldKind::Textarea
                    )
            })
            .map(|f| (f.name.clone(), f.value.clone())),
    );
    if let Some(target) = native::build_get_form_url(&base, &form.form_action, &fields)
        && target.https
        && target.same_origin(&base)
        && let Some(url) = address::validated(&target.document())
    {
        Message::Link(url)
    } else {
        Message::Notice("Unsupported form submission")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_fonts_only_when_the_entire_article_fits() {
        engine::register_names();
        let fits = |s: &str| can_share_ui_fonts(&dom::parse(s));
        assert!(fits(
            "<h1>Along the coast</h1><p>It’s a café &amp; a shop…</p>"
        ));
        assert!(!fits("<p>Κύματα</p>"));
        assert!(!fits("<p>&#x410;</p>"));
        assert!(!fits("<img alt='Łódź'>"));
        assert!(!fits("<textarea></textarea>"));
        assert!(!fits("<input type=search>"));
    }

    #[test]
    fn text_responses_cannot_insert_markup_or_fetch_resources() {
        let content = "<link rel='stylesheet' href='https://x.example/a'>\nA &amp; Ω";
        let url = native::Url::parse("https://example.org/").unwrap();
        let plain = as_document(content.to_owned(), "text/plain; charset=utf-8");
        let (doc, _) = parse_page(&plain, Some(&url));
        assert!(linked_styles(&doc, &url, Default::default()).is_empty());
        assert_eq!(doc.text(1), content);
        assert_eq!(as_document(content.to_owned(), "text/html"), content);
    }

    #[test]
    fn stock_fallback_displays_embedded_text_without_requesting_shell_styles() {
        let site = native::Url::parse("https://example.org/post").unwrap();
        let html = r#"<meta property="og:title" content="Bird islands">
            <meta property="og:description" content="A trip to the islands in December.">
            <link rel="stylesheet" href="/unused.css">
            <script type="application/ld+json">{"@type":"NewsArticle","articleBody":"The cliffs are home to a colony of puffins."}</script>
            <body><div id="root"></div><script src="/app.js"></script></body>"#;
        let (doc, fetch) = parse_page(html, Some(&site));
        assert!(!fetch);
        assert!(doc.text(1).contains("a colony of puffins"));
        assert!(linked_styles(&doc, &site, Default::default()).is_empty());
    }

    #[test]
    fn select_only_applicable_public_styles_past_the_old_cutoff() {
        let site = native::Url::parse("https://example.org/page").unwrap();
        let html = r#"<link rel="stylesheet" href="http://example.org/downgrade.css">
            <link rel="stylesheet" href="https://127.0.0.1/local.css">
            <link rel="stylesheet" href="paper.css" media="print">
            <link rel="preload" href="later.css">
            <link rel="Alternate StyleSheet" href="page.css" media="screen">
            <link rel="stylesheet" href="/page.css">
            <link rel="stylesheet" href="/1"><link rel="stylesheet" href="/2">
            <link rel="stylesheet" href="/3"><link rel="stylesheet" href="/4">
            <link rel="stylesheet" href="/5"><link rel="stylesheet" href="/6">"#;
        let (doc, fetch) = parse_page(html, Some(&site));
        assert!(fetch);
        let urls = linked_styles(&doc, &site, Default::default());
        assert_eq!(urls.len(), 7);
        assert_eq!(urls[0].1.document(), "https://example.org/page.css");
        assert_eq!(urls[6].1.document(), "https://example.org/6");
    }

    #[test]
    fn rapid_replacement_waits_for_a_slot_and_only_opens_the_last_address() {
        let mut engine = Portable::new();
        let a = engine.page_slots.claim().unwrap();
        let b = engine.page_slots.claim().unwrap();
        assert!(engine.page_slots.claim().is_none());
        let picture = engine.image_slots.claim().unwrap();
        assert!(engine.image_slots.claim().is_none());
        drop(picture);
        assert!(engine.create(1, PAGE_H));
        let mut events = Vec::new();
        for _ in 0..100 {
            engine.send(1, Request::Load("violethue://guide".into(), 0));
            engine.pump(&mut events);
        }
        assert!(events.is_empty());
        assert!(engine.has_work());
        engine.send(1, Request::Stop);
        drop(a);
        engine.pump(&mut events);
        assert!(!engine.has_work());
        assert!(events.is_empty());
        engine.send(1, Request::Load("violethue://coast".into(), 0));
        assert!(
            engine.views[&1].work == Work::Running,
            "a free worker should start before the next poll"
        );
        engine.pump(&mut events);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        // A delivered result also holds its slot until pump consumes it.
        while engine.has_work() {
            assert!(engine.page_slots.claim().is_none());
            engine.pump(&mut events);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(engine.page_slots.claim().is_some());
        drop(b);
        let loaded: Vec<_> = events
            .iter()
            .filter_map(|(_, msg)| match msg {
                Message::Location(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(loaded, ["violethue://coast"]);
    }

    #[test]
    fn same_document_history_reuses_layout_offsets_and_edited_forms() {
        use crate::{
            browser::{Action, Browser},
            profile::Profile,
            tabs::Status,
        };
        let mut app = Browser::new(Portable::new(), Profile::default());
        let _slots = [
            app.engine.page_slots.claim().unwrap(),
            app.engine.page_slots.claim().unwrap(),
        ];
        app.act(Action::Guide);
        let id = app.tabs.active().unwrap();
        // Substitute a deterministic web layout before any worker can run.
        let base = "https://example.org/page?id=1";
        let part = format!("{base}#notes");
        let view = app.engine.views.get_mut(&id).unwrap();
        view.work = Work::Idle;
        view.url = base.into();
        view.layout.height = 7000;
        view.layout.anchors.insert("notes".into(), 2100);
        app.receive(id, Message::Location(base.into()));
        app.receive(id, Message::Title("Field Notes".into()));
        app.receive(id, Message::Ready);
        app.tabs.current_mut().unwrap().protected_input = true;
        app.engine.send(id, Request::Scroll(0, 400, 0, 350));
        app.update(1);
        app.receive(id, Message::Link(part.clone()));
        assert_eq!(app.engine.views[&id].y, 2100);
        assert_eq!(app.tabs.current().unwrap().label(), "Field Notes");
        app.engine.send(id, Request::Scroll(0, 400, 0, 75));
        app.update(2);
        app.act(Action::Back);
        assert_eq!(app.tabs.current().unwrap().url(), base);
        assert_eq!(app.engine.views[&id].y, 350);
        app.act(Action::Forward);
        assert_eq!(app.tabs.current().unwrap().url(), part);
        assert_eq!(app.engine.views[&id].y, 2175);
        assert!(app.tabs.current().unwrap().protected_input);
        assert_eq!(app.tabs.current().unwrap().status, Status::Ready);
        assert!(!app.engine.has_work());
        app.receive(
            id,
            Message::Link("https://example.org/page?id=2#notes".into()),
        );
        assert!(app.engine.has_work(), "a new query must request a new page");
    }

    #[test]
    fn search_results_use_stock_unwrapping_and_keep_the_fragment() {
        let start = "https://lite.duckduckgo.com/lite/?q=test";
        let through = "/l/?uddg=https%3A%2F%2Fexample.org%2Fguide%23map";
        assert_eq!(
            resolve(start, through).as_deref(),
            Some("https://example.org/guide#map")
        );
        assert_eq!(
            resolve("https://example.org/a/b", "../news#tide").as_deref(),
            Some("https://example.org/news#tide")
        );
        assert!(resolve(start, "javascript:alert(1)").is_none());
        assert!(resolve(start, "file:///private").is_none());
    }
}
