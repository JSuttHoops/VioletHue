//! All geometry is expressed in Violet physical pixels. The paint pass
//! produces the hit map used for the next gesture, in the same z-order.
mod background;
mod brand;
mod deck;
mod keyboard;
#[cfg(feature = "media")]
mod player;
mod reading;
mod sheets;
mod symbol;

use crate::address::{self, Intent, Provider};
use crate::browser::*;
use crate::edit::Key;
use crate::tabs::{Id, Status, Tab};
use crate::web::Engine;
use background::Background;
use engine::violet::{Canvas, Color, Fonts, Rect, mix};
use symbol::{Icon, draw as symbol};

const INK: u32 = 0xff1b1922;
const MUTED: u32 = 0xff635f70;
const FAINT: u32 = 0xffaaa6b2;
const RULE: u32 = 0xffdcd9e4;
const PRIMARY: u32 = 0xff6b40dc;
const PURPLE: u32 = 0xff5931c8;
const PAPER: u32 = 0xfffaf9fc;
const WHITE: u32 = 0xffffffff;
const SOFT: u32 = 0xffeeebf3;
const LILAC: u32 = 0xffeae2ff;
const RED: u32 = 0xffba3448;
const FIELD: u32 = 0xffe8e7ee;
const R: fn(i32, i32, i32, i32) -> Rect = Rect::new;

pub struct Renderer {
    fonts: Fonts,
    wash: Background,
    previews: deck::Thumbnails,
    caret: Option<keyboard::Caret>,
}
impl Default for Renderer {
    fn default() -> Self {
        Self {
            fonts: Fonts::faceplate(),
            wash: Background::default(),
            previews: deck::Thumbnails::default(),
            caret: None,
        }
    }
}
impl Renderer {
    pub fn clear(&mut self) {
        self.previews = deck::Thumbnails::default();
        self.caret = None;
    }
    pub fn expire_previews(&mut self, now: u64) {
        self.previews.expire(now);
    }
    /// The caller keeps the canvas between frames and presents the returned area.
    pub fn draw<E: Engine>(&mut self, app: &mut Browser<E>, c: &mut Canvas) -> Rect {
        if !app.focused {
            self.clear();
            return R(0, 0, 0, 0);
        }
        if std::mem::take(&mut app.invalidate_previews) {
            self.clear();
        }
        self.previews.maintain(app);
        c.reset_clip();
        let repaint = std::mem::take(&mut app.repaint);
        if repaint == Repaint::Bloom {
            self.wash.restore_light(c, brand::DAMAGE);
            brand::draw(
                c,
                brand::CENTER,
                brand::PITCH,
                if app.opening { app.now } else { BLOOM_MS },
            );
            app.dirty = false;
            return brand::DAMAGE;
        }
        if repaint == Repaint::Caret
            && matches!(app.panel, Panel::Search | Panel::Find | Panel::Instance)
            && let Some(caret) = &self.caret
        {
            app.dirty = false;
            return caret.paint(c, app.caret_on(app.now));
        }
        self.caret = None;
        let mut u = Ui {
            c,
            f: &self.fonts,
            hits: Hits::default(),
            held: app.held.as_ref(),
            large: app.prefs.larger_text,
            list_max: 0,
            caret: &mut self.caret,
        };
        #[cfg(feature = "media")]
        if let Some(player) = &app.player {
            u.player(player);
            app.hits = Hits::default();
            app.dirty = false;
            return R(0, 0, W, H);
        }
        if repaint == Repaint::Toolbar
            && app.panel == Panel::Page
            && let Some(tab) = app.tabs.current()
            && tab.loading()
        {
            // The rest of the canvas and all hit targets are unchanged.
            u.toolbar(app, tab);
            app.dirty = false;
            return R(0, BOTTOM, W, H);
        }
        u.c.fill(R(0, 0, W, TOP), PAPER);
        if app.panel == Panel::Deck {
            u.deck(app, &self.wash, &mut self.previews);
        } else if app.expanding_tab() && u.expand_tab(app, &self.previews) {
            // Ignore taps until the live page replaces the moving preview.
            u.hits = Hits::default();
        } else {
            if let Some(tab) = app.tabs.current() {
                u.page(app, tab);
            } else {
                u.empty(app, &self.wash);
            }
            if app.panel != Panel::Page {
                u.hits = Hits::default();
                if app.panel != Panel::Appearance
                    && (app.tabs.active().is_some() || app.panel != Panel::Search)
                {
                    let alpha = app.sheet.value(app.now);
                    u.c.round_rect_alpha(R(0, TOP, W, H), 0., 0xff171525, 0.18 * alpha);
                }
                u.hit(R(0, TOP, W, H), Action::Dismiss);
                match app.panel {
                    Panel::Search | Panel::Find | Panel::Instance => u.search(app),
                    Panel::Menu => u.menu(app),
                    Panel::Appearance => u.appearance(app),
                    _ => u.sheet(app),
                }
            } else if app.keyboard {
                u.web_keys(app);
            } else if app
                .tabs
                .active()
                .and_then(|id| app.engine.proposal(id))
                .is_some()
            {
                let b = R(24, 1140, 696, 1388);
                u.shadow(b, 42., 0.12);
                u.c.round_rect(b, 42., PAPER);
                u.hit(b, Action::Idle);
                u.mid("Save this password?", 360, 1204, 610, medium(34, INK));
                u.pill(
                    R(54, 1260, 346, 1358),
                    "Not now",
                    LILAC,
                    PURPLE,
                    Action::SkipLogin,
                );
                u.pill(
                    R(374, 1260, 666, 1358),
                    "Review",
                    PRIMARY,
                    PAPER,
                    Action::AskLogin(true),
                );
            }
        }
        u.notification(app);
        app.hits = u.hits;
        app.list_max = u.list_max;
        app.list_y = app.list_y.min(app.list_max);
        app.dirty = false;
        R(0, 0, W, H)
    }
}

#[derive(Clone, Copy)]
struct LabelStyle {
    size: i32,
    medium: bool,
    ink: Color,
}

fn medium(size: i32, ink: Color) -> LabelStyle {
    LabelStyle {
        size,
        medium: true,
        ink,
    }
}

fn regular(size: i32, ink: Color) -> LabelStyle {
    LabelStyle {
        size,
        medium: false,
        ink,
    }
}

struct Ui<'a> {
    c: &'a mut Canvas,
    f: &'a Fonts,
    hits: Hits,
    held: Option<&'a Action>,
    large: bool,
    list_max: i32,
    caret: &'a mut Option<keyboard::Caret>,
}

impl Ui<'_> {
    fn hit(&mut self, r: Rect, a: Action) {
        self.hits
            .add(r.intersect(self.c.clip()).intersect(R(0, TOP, W, H)), a);
    }
    fn pressed(&self, a: &Action) -> bool {
        self.held == Some(a)
    }
    fn size(&self, n: i32) -> i32 {
        if self.large { n + 4 } else { n }
    }
    fn label(&mut self, s: &str, x: i32, y: i32, w: i32, style: LabelStyle, center: bool) {
        let LabelStyle { size, medium, ink } = style;
        if w <= 0 {
            return;
        }
        let f = if medium {
            self.f.medium(size as f32)
        } else {
            self.f.regular(size as f32)
        };
        let short = fit(&f, s, w);
        let base = y + (f.ascent() + f.descent()) / 2;
        if center {
            f.centered(self.c, &short, x, x + w, base, ink);
        } else {
            f.draw(self.c, &short, x, base, ink);
        }
    }
    fn left(&mut self, s: &str, x: i32, y: i32, w: i32, style: LabelStyle) {
        self.label(s, x, y, w, style, false);
    }
    fn mid(&mut self, s: &str, x: i32, y: i32, w: i32, style: LabelStyle) {
        self.label(s, x - w / 2, y, w, style, true);
    }
    fn icon(&mut self, i: Icon, x: i32, y: i32, size: i32, ink: u32) {
        symbol(self.c, i, x, y, size, ink);
    }
    fn button(&mut self, i: Icon, x: i32, y: i32, size: i32, ink: u32, a: Action) {
        let pressed = self.pressed(&a);
        if pressed {
            self.c.circle(x as f32, y as f32, 38., LILAC);
        }
        self.icon(i, x, y, size, if pressed { PRIMARY } else { ink });
        if a != Action::Idle {
            self.hit(R(x - 44, y - 46, x + 44, y + 46), a);
        }
    }
    fn pill(&mut self, r: Rect, text: &str, bg: Color, ink: Color, a: Action) {
        let pressed = self.pressed(&a);
        self.c.round_rect(
            r,
            r.height() as f32 / 2.,
            if pressed { mix(bg, PRIMARY, 0.16) } else { bg },
        );
        self.mid(
            text,
            (r.x0 + r.x1) / 2,
            (r.y0 + r.y1) / 2,
            r.width() - 24,
            medium(self.size(29), ink),
        );
        self.hit(r, a);
    }
    fn shadow(&mut self, r: Rect, radius: f32, strength: f32) {
        for (spread, opacity) in [(19, 0.024), (12, 0.032), (6, 0.049), (2, 0.055)] {
            self.c.round_rect_alpha(
                r.offset(0, 9).inset(-spread),
                radius + spread as f32,
                0xff2e2149,
                opacity * strength,
            );
        }
    }
    fn empty<E: Engine>(&mut self, app: &Browser<E>, wash: &Background) {
        let search = matches!(
            app.panel,
            Panel::Search | Panel::Providers | Panel::Instance
        );
        wash.paint(self.c, TOP as usize, true);
        let cy = if search { brand::CENTER } else { 530 };
        let pitch = if search { brand::PITCH } else { 7. };
        brand::draw(
            self.c,
            cy,
            pitch,
            if app.opening { app.now } else { BLOOM_MS },
        );
        self.mid("VioletHue", W / 2, cy + 121, W, medium(70, INK));
        if !search {
            let r = R(44, 772, W - 44, 886);
            self.shadow(r, 57., 0.6);
            self.c.round_rect(r, 57., WHITE);
            self.icon(Icon::Search, 98, 829, 41, MUTED);
            self.left(
                "Search or enter address",
                142,
                829,
                490,
                regular(self.size(32), MUTED),
            );
            self.icon(Icon::Arrow, 617, 829, 37, PRIMARY);
            self.hit(r, Action::New);
            let pins = app.prefs.pins.iter().take(3);
            for (n, p) in pins.enumerate() {
                let y = 976 + n as i32 * 100;
                self.badge(None, &p.url, &p.title, 88, y, 44);
                self.left(
                    &address::display_title(&p.title, &p.url),
                    137,
                    y,
                    476,
                    medium(self.size(30), INK),
                );
                if p.offline.is_some() {
                    self.icon(Icon::Book, 632, y, 34, PRIMARY);
                } else {
                    self.icon(Icon::Forward, 632, y, 25, MUTED);
                }
                self.hit(
                    R(38, y - 48, W - 38, y + 48),
                    Action::OpenPin(p.url.clone()),
                );
            }
            self.button(Icon::Home, 79, 1497, 42, MUTED, Action::Home);
            self.pill(
                R(208, 1449, 512, 1545),
                "Explore VioletHue",
                WHITE,
                PURPLE,
                Action::Guide,
            );
            self.button(Icon::Gear, W - 79, 1497, 46, MUTED, Action::Settings);
        }
    }
    fn page<E: Engine>(&mut self, app: &Browser<E>, tab: &Tab) {
        let v = app.viewport();
        if !E::OPAQUE_FRAME {
            self.c.fill(v, WHITE);
        }
        self.c.set_clip(v);
        let rendered = !matches!(tab.status, Status::Failed(_) | Status::Paused)
            && app.engine.paint(tab.id, self.c, v);
        if !rendered {
            if E::OPAQUE_FRAME {
                self.c.fill(v, WHITE);
            }
            let mut action = Some(("Reload", Action::Reload));
            let text = match tab.status {
                Status::Failed(engine::shield::BLOCK_MESSAGE) => {
                    action = Some(("Ad blocking", Action::Shield));
                    engine::shield::BLOCK_MESSAGE
                }
                Status::Failed(why) => why,
                Status::Paused => {
                    action = Some(("Resume", Action::Pick(tab.id)));
                    "This tab is paused"
                }
                Status::Stopped => "Loading stopped",
                Status::Loading(start) => {
                    action = None;
                    {
                        let ms = app.now.saturating_sub(start);
                        let pulse = if app.prefs.reduced_motion || ms >= LONG_LOAD_MS {
                            1.
                        } else {
                            0.5 + 0.5 * ((ms % 1600) as f32 * std::f32::consts::TAU / 1600.).cos()
                        };
                        let center = (v.y0 + v.y1) / 2;
                        brand::draw(self.c, center, 3.4 + 0.3 * pulse, BLOOM_MS);
                        if tab.script && app.engine.scripts() == crate::web::ScriptState::Starting {
                            self.mid(
                                "Starting Ladybird",
                                W / 2,
                                center - 162,
                                W - 80,
                                medium(self.size(30), PRIMARY),
                            );
                        }
                        if ms >= LONG_LOAD_MS {
                            action = Some(("Stop loading", Action::Reload));
                        }
                    }
                    ""
                }
                _ => {
                    action = None;
                    ""
                }
            };
            let cy = (v.y0 + v.y1) / 2;
            if !text.is_empty() {
                self.icon(
                    match tab.status {
                        Status::Paused => Icon::Pause,
                        Status::Failed(engine::shield::BLOCK_MESSAGE) => Icon::Shield,
                        _ => Icon::Globe,
                    },
                    W / 2,
                    cy - 165,
                    72,
                    PRIMARY,
                );
                self.mid(text, W / 2, cy - 59, W - 66, medium(self.size(35), INK));
                self.mid(
                    &address::host(tab.url()),
                    W / 2,
                    cy + 8,
                    W - 80,
                    regular(self.size(27), MUTED),
                );
            }
            if let Some((label, act)) = action {
                let offer_lightweight = E::FULL
                    && tab.script
                    && act == Action::Reload
                    && !tab.protected_input
                    && tab.current().offline.is_none();
                self.pill(R(206, cy + 75, 514, cy + 171), label, LILAC, PURPLE, act);
                if offer_lightweight {
                    self.pill(
                        R(126, cy + 193, 594, cy + 289),
                        "Use lightweight mode",
                        PAPER,
                        PRIMARY,
                        Action::ToggleEngine,
                    );
                }
            }
        } else {
            self.hit(v, Action::Page);
        }
        self.c.reset_clip();
        if !app.keyboard {
            self.toolbar(app, tab);
        }
    }
    fn toolbar<E: Engine>(&mut self, app: &Browser<E>, tab: &Tab) {
        if tab.status == Status::Ready && tab.current().reader_scroll.is_some() {
            self.reading_bar(app, tab);
            return;
        }
        self.c.fill(R(0, BOTTOM, W, H), PAPER);
        self.c.fill(R(0, BOTTOM, W, BOTTOM + 1), RULE);
        let y = BOTTOM + 68;
        let field = R(105, y - 47, 500, y + 47);
        self.c.round_rect(
            field,
            47.,
            if self.pressed(&Action::Edit) {
                LILAC
            } else {
                FIELD
            },
        );
        self.hit(field, Action::Edit);
        let back = tab.back();
        self.button(
            Icon::Back,
            54,
            y,
            45,
            if back { INK } else { FAINT },
            if back { Action::Back } else { Action::Idle },
        );
        let busy = self.loading(tab, app.now, app.prefs.reduced_motion, 146, y);
        let http = tab.url().starts_with("http:");
        let left = if busy {
            190
        } else if http {
            172
        } else {
            117
        };
        if http && !busy {
            self.icon(Icon::Info, 142, y, 36, RED);
        }
        let left = if tab.script {
            self.mid("JS", left + 20, y, 48, medium(self.size(22), PRIMARY));
            left + 48
        } else {
            left
        };
        let host = address::host(tab.url());
        self.host_label(
            &host,
            left,
            field.x1 - 13,
            y,
            self.size(27),
            if http { RED } else { INK },
        );
        self.button(Icon::Tabs, 561, y, 48, INK, Action::Deck);
        self.mid(
            &app.tabs.all.len().to_string(),
            565,
            y - 4,
            28,
            medium(17, INK),
        );
        self.button(Icon::Dots, 664, y, 48, INK, Action::Menu);
        if let Status::Loading(start) = tab.status {
            let ms = app.now.saturating_sub(start);
            let progress = if app.prefs.reduced_motion {
                0.18
            } else if ms >= LONG_LOAD_MS {
                // The page worker reports navigation start/finish without a
                // byte count. A long load should never look stuck at 93%.
                let cycle = (ms - LONG_LOAD_MS) as f32 * std::f32::consts::TAU / 4200.;
                0.56 + 0.37 * cycle.cos()
            } else {
                0.08 + 0.85 * (1. - (-(ms as f32) / 1900.).exp())
            };
            self.c.round_rect(
                R(0, BOTTOM, (W as f32 * progress) as i32, BOTTOM + 4),
                2.,
                PRIMARY,
            );
        }
    }
    fn host_label(&mut self, host: &str, left: i32, right: i32, y: i32, size: i32, ink: Color) {
        let f = self.f.medium(size as f32);
        let w = right - left;
        let mut tail = host;
        if f.width(tail) > w {
            while !tail.is_empty() && f.width(tail) > w - f.width("…") {
                tail = &tail[tail.chars().next().unwrap().len_utf8()..];
            }
            self.mid(
                &format!("…{tail}"),
                (left + right) / 2,
                y,
                w,
                medium(size, ink),
            );
        } else {
            self.mid(host, (left + right) / 2, y, w, medium(size, ink));
        }
    }
    fn loading(&mut self, tab: &Tab, now: u64, reduced: bool, x: i32, y: i32) -> bool {
        let Status::Loading(start) = tab.status else {
            return false;
        };
        let elapsed = now.saturating_sub(start);
        if elapsed < 180 {
            return false;
        }
        for i in -2..=2 {
            let phase = elapsed.min(LONG_LOAD_MS) as f32 * 0.009
                + elapsed.saturating_sub(LONG_LOAD_MS) as f32 * 0.004
                + i as f32 * 0.85;
            let wave = if reduced { 0. } else { phase.sin() };
            self.c.circle(
                (x + i * 11) as f32,
                y as f32 + wave * 7.,
                3.8 + wave * 0.7,
                PRIMARY,
            );
        }
        true
    }
    fn notification<E: Engine>(&mut self, app: &Browser<E>) {
        let undo = app.tabs.closed.as_ref().is_some_and(|(_, t)| app.now < *t);
        let text = if let Some((text, _)) = &app.toast {
            text.as_str()
        } else if undo {
            "Tab closed"
        } else {
            return;
        };
        let cy = match app.panel {
            Panel::Deck => 1254,
            Panel::Page if !app.keyboard => 1358,
            _ => 155,
        };
        let undo = undo && app.toast.is_none();
        let r = R(66, cy - 47, W - 66, cy + 47);
        self.shadow(r, 47., 0.7);
        self.c.round_rect(r, 47., 0xff262230);
        if undo {
            self.left(text, 105, cy, 318, medium(29, WHITE));
            self.mid("Undo", 556, cy, 152, medium(29, 0xffd3c0ff));
            self.hit(r, Action::Undo);
        } else {
            self.mid(text, W / 2, cy, r.width() - 38, medium(28, WHITE));
        }
    }
}

// Bound work for untrusted, unusually long strings. SDK Face::fit is linear
// in the number of truncations, each of which otherwise remeasures the text.
fn fit<'a>(f: &engine::violet::Face, text: &'a str, w: i32) -> std::borrow::Cow<'a, str> {
    let mut end = text.len().min(512);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let s = &text[..end];
    if s.len() == text.len() && f.width(s) <= w {
        return s.into();
    }
    let mut out = String::new();
    let limit = w - f.width("…");
    for ch in s.chars() {
        out.push(ch);
        if f.width(&out) > limit {
            out.pop();
            break;
        }
    }
    out.push('…');
    out.into()
}
