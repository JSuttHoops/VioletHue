use super::*;
use engine::violet::text::cluster_ends;

// Save the small strip beneath the caret, including any glyph overhang.
// Idle blinks do not require another page, keyboard or suggestions pass.
pub(super) struct Caret {
    rect: Rect,
    under: [[Color; 4]; 48],
}

impl Caret {
    fn capture(c: &Canvas, x: i32, y: i32) -> Option<Self> {
        let rect = R(x, y - 24, x + 4, y + 24);
        let clipped = rect.intersect(c.clip());
        if clipped.width() != 4 || clipped.height() != 48 {
            return None;
        }
        let mut under = [[0; 4]; 48];
        for (row, y) in under.iter_mut().zip(rect.y0..rect.y1) {
            let offset = y as usize * c.w + x as usize;
            row.copy_from_slice(&c.px[offset..offset + 4]);
        }
        Some(Self { rect, under })
    }
    pub(super) fn paint(&self, c: &mut Canvas, on: bool) -> Rect {
        for (row, y) in self.under.iter().zip(self.rect.y0..self.rect.y1) {
            let offset = y as usize * c.w + self.rect.x0 as usize;
            c.px[offset..offset + 4].copy_from_slice(row);
        }
        if on {
            c.round_rect(self.rect, 2., PRIMARY);
        }
        self.rect
    }
}

// Leave some text visible after the caret when editing in the middle of a
// long URL. Return a byte offset into the original text for touch hit testing.
fn window_start(text: &str, cursor: usize, width: i32, face: &engine::violet::Face) -> usize {
    if face.width(text) <= width {
        return 0;
    }
    let room = width - face.width(&text[cursor..]).min(width / 3);
    if face.width(&text[..cursor]) <= room {
        return 0;
    }
    let ends: Vec<_> = cluster_ends(&text[..cursor]).collect();
    let first = ends.partition_point(|&at| face.width(&text[at..cursor]) > room);
    ends.get(first).copied().unwrap_or(cursor)
}

impl Ui<'_> {
    pub(super) fn web_keys<E: Engine>(&mut self, a: &Browser<E>) {
        self.c.fill(R(0, EDIT_BOTTOM, W, KEYS_Y), PAPER);
        self.c.fill(R(0, EDIT_BOTTOM, W, EDIT_BOTTOM + 1), RULE);
        self.button(
            Icon::Down,
            62,
            EDIT_BOTTOM + 60,
            38,
            INK,
            Action::Key(Key::Tab),
        );
        if let Some((target, filled)) = a.tabs.active().and_then(|id| a.engine.login(id)) {
            let host = target
                .origin
                .as_deref()
                .map(|s| s.trim_start_matches("https://"))
                .unwrap_or("VioletHue");
            let y = EDIT_BOTTOM + 60;
            let right = if filled { 402 } else { 548 };
            let card = R(112, y - 50, right, y + 50);
            let action = Action::AskLogin(false);
            let tint = if self.pressed(&action) {
                mix(LILAC, PRIMARY, 0.18)
            } else {
                LILAC
            };
            self.c.round_rect(card, 29., tint);
            let x = 149.;
            let cy = y as f32;
            self.c.circle(x, cy - 10., 12., PURPLE);
            self.c.circle(x, cy - 10., 4., tint);
            self.c.line(x, cy, x, cy + 18., 5., PURPLE);
            self.c.line(x, cy + 8., x + 7., cy + 8., 4., PURPLE);
            self.c.line(x, cy + 16., x + 6., cy + 16., 4., PURPLE);
            let account = a.recent_account(&target);
            self.left(host, 181, y - 18, right - 198, regular(21, PURPLE));
            self.left(
                account.unwrap_or("Passwords"),
                181,
                y + 16,
                right - 198,
                medium(26, INK),
            );
            self.hit(card, action);
            if filled {
                self.pill(
                    R(414, y - 42, 550, y + 42),
                    "Save",
                    LILAC,
                    PURPLE,
                    Action::AskLogin(true),
                );
            }
        } else if let Some(tab) = a.tabs.current() {
            self.host_label(
                &address::host(tab.url()),
                125,
                535,
                EDIT_BOTTOM + 60,
                25,
                INK,
            );
        }
        self.pill(
            R(552, EDIT_BOTTOM + 17, 708, KEYS_Y - 17),
            "Done",
            LILAC,
            PURPLE,
            Action::DismissKeyboard,
        );
        self.keys(a, 0, true);
    }
    pub(super) fn search<E: Engine>(&mut self, a: &Browser<E>) {
        let find = a.panel == Panel::Find;
        let instance = a.panel == Panel::Instance;
        let search = a.panel == Panel::Search;
        let input = &a.editor;
        let matches = if !search {
            vec![]
        } else {
            a.tabs.suggestions(input.query(), &a.prefs.pins)
        };
        let intent = if search {
            address::classify(&input.value)
        } else {
            Intent::Empty
        };
        let action = search && !input.query().is_empty();
        let rows = matches.len() as i32 + i32::from(action);
        let extra = search && rows == 0 && a.tabs.all.is_empty();
        let row_h = if self.large { 104 } else { 94 };
        let dy = ((1. - a.sheet.value(a.now)) * 156.) as i32;
        let top = KEYS_Y + dy
            - if instance {
                505
            } else {
                148 + (rows + i32::from(extra)) * row_h
            };
        self.surface(top, a.prefs.solid_sheets);
        if instance {
            self.left(
                "SearXNG instance",
                44,
                top + 82,
                578,
                medium(self.size(39), INK),
            );
            self.left(
                "Choose a server you trust. Its operator",
                44,
                top + 156,
                641,
                regular(self.size(26), MUTED),
            );
            self.left(
                "can see the searches you send.",
                44,
                top + 197,
                641,
                regular(self.size(26), MUTED),
            );
        }
        let y = top + if instance { 290 } else { 77 };
        let right = if find { 406 } else { W - 111 };
        let field = R(24, y - 46, right, y + 46);
        self.c.round_rect(field, 46., 0xffe7e6ef);
        self.icon(
            if find {
                Icon::Find
            } else if instance {
                Icon::Link
            } else {
                Icon::Search
            },
            72,
            y,
            39,
            if search { PRIMARY } else { MUTED },
        );
        self.hit(field, Action::SelectAddress);
        if search {
            self.hit(R(24, y - 46, 102, y + 46), Action::Providers);
        }
        let clear = !input.value.is_empty();
        let paste = a.clipboard.is_some() && !find && !clear;
        let end = field.x1
            - if clear {
                80
            } else if paste {
                102
            } else {
                21
            };
        let size = self.size(if instance { 26 } else { 31 });
        let f = self.f.regular(size as f32);
        let left = 110;
        self.c.set_clip(R(left - 3, y - 36, end, y + 36));
        if input.value.is_empty() {
            self.left(
                if find {
                    "Find on page"
                } else if instance {
                    "https://example.org"
                } else {
                    "Search or enter address"
                },
                left + 5,
                y,
                end - left - 6,
                regular(size, MUTED),
            );
        }
        let start = if input.selected {
            0
        } else {
            window_start(&input.value, input.cursor, end - left - 8, &f)
        };
        let s = &input.value[start..];
        let cursor_at = f.width(&s[..input.cursor - start]);
        let x = left;
        if input.selected {
            self.c.round_rect(
                R(left - 3, y - 26, left + cursor_at + 4, y + 27),
                6.,
                0xffd6c6ff,
            );
        }
        f.draw(self.c, s, x, y + (f.ascent() + f.descent()) / 2, INK);
        if !input.selected {
            *self.caret = Caret::capture(self.c, x + cursor_at, y);
            if a.caret_on(a.now) {
                self.c.round_rect(
                    R(x + cursor_at, y - 24, x + cursor_at + 4, y + 24),
                    2.,
                    PRIMARY,
                );
            }
        }
        self.c.reset_clip();
        // Target the nearest end of a rendered glyph. The scan stops at
        // the clipped edge, including when the address is several KiB long.
        let mut previous = 0;
        let mut edge = left - 8;
        let mut pen = x;
        for byte in cluster_ends(s) {
            let right = x + f.width(&s[..byte]);
            let mid = ((pen + right) / 2).min(end);
            if mid > edge {
                self.hit(
                    R(edge, y - 46, mid, y + 46),
                    Action::Caret(start + previous),
                );
                edge = mid;
            }
            if edge >= end {
                break;
            }
            pen = right;
            previous = byte;
        }
        if edge < end {
            self.hit(
                R(edge, y - 46, end, y + 46),
                Action::Caret(start + previous),
            );
        }
        if clear {
            self.c.circle((field.x1 - 43) as f32, y as f32, 19., MUTED);
            self.button(
                Icon::Close,
                field.x1 - 43,
                y,
                23,
                WHITE,
                Action::Key(Key::Clear),
            );
        } else if paste {
            self.mid("Paste", field.x1 - 56, y, 94, medium(24, PURPLE));
            self.hit(
                R(field.x1 - 115, y - 46, field.x1, y + 46),
                Action::Key(Key::Paste),
            );
        }
        if instance {
            self.button(Icon::Close, 659, y, 35, INK, Action::Dismiss);
            if a.prefs.searx_endpoint.is_some() {
                self.pill(
                    R(28, top + 376, 344, top + 464),
                    "Forget instance",
                    FIELD,
                    RED,
                    Action::ForgetInstance,
                );
            }
            if clear && a.clipboard.is_some() {
                self.pill(
                    R(360, top + 376, 690, top + 464),
                    "Paste link",
                    LILAC,
                    PURPLE,
                    Action::Key(Key::Paste),
                );
            } else if a.prefs.searx_endpoint.is_none() {
                self.left(
                    "Type or paste an HTTPS link",
                    48,
                    top + 420,
                    620,
                    regular(self.size(24), MUTED),
                );
            }
            let valid = address::searx_endpoint(&input.value).is_some();
            self.keys(a, dy, valid);
            return;
        } else if find {
            if let Some((n, total)) = a.tabs.current().and_then(|t| t.find) {
                self.mid(&format!("{n}/{total}"), 461, y, 105, medium(22, MUTED));
            }
            self.button(Icon::Up, 543, y, 32, INK, Action::Match(-1));
            self.button(Icon::Down, 609, y, 32, INK, Action::Match(1));
            self.button(Icon::Close, 678, y, 34, INK, Action::Dismiss);
        } else {
            self.c.circle(659., y as f32, 44., 0xffebe9f1);
            self.button(Icon::Down, 659, y, 35, INK, Action::Dismiss);
        }
        let mut cy = top + 133 + row_h / 2;
        if action {
            let (label, sub) = match &intent {
                Intent::Search(q) => (
                    q.clone(),
                    a.prefs
                        .provider
                        .map_or("Choose search provider".into(), |p| {
                            format!("{}  ›", p.name())
                        }),
                ),
                Intent::Open(url) => (address::host(url), "Open".into()),
                _ => ("Check this address".into(), "".into()),
            };
            self.icon(
                if matches!(intent, Intent::Open(_)) {
                    Icon::Globe
                } else {
                    Icon::Search
                },
                65,
                cy,
                39,
                PRIMARY,
            );
            let text_w = self.f.medium(24.).width(&sub).min(320);
            let w = W - 112 - text_w - 80;
            self.left(
                &label,
                112,
                cy,
                w,
                medium(
                    self.size(29),
                    if intent == Intent::Invalid { RED } else { INK },
                ),
            );
            self.left(&sub, W - 44 - text_w, cy, text_w + 3, medium(24, PURPLE));
            self.hit(
                R(18, cy - row_h / 2, W - 18, cy + row_h / 2),
                Action::Key(Key::Enter),
            );
            if matches!(intent, Intent::Search(_)) {
                self.hit(
                    R(W - 64 - text_w, cy - row_h / 2, W - 18, cy + row_h / 2),
                    Action::Providers,
                );
            }
            cy += row_h;
        }
        for m in matches {
            let tab = m.id.and_then(|id| a.tabs.by_id(id));
            self.badge(tab, &m.url, &m.title, 65, cy, 42);
            self.left(&m.title, 111, cy, 379, medium(self.size(29), INK));
            let go = if let Some(id) = m.id {
                let hint = if tab.is_some_and(|t| t.status == Status::Paused) {
                    "Resume tab"
                } else if Some(id) == a.tabs.active() {
                    "Current tab"
                } else {
                    "Switch to tab"
                };
                self.mid(hint, 593, cy, 194, medium(24, MUTED));
                Action::Pick(id)
            } else {
                self.icon(Icon::Star, 649, cy, 31, PRIMARY);
                Action::OpenPin(m.url)
            };
            self.hit(R(20, cy - row_h / 2, W - 20, cy + row_h / 2), go);
            cy += row_h;
        }
        if extra {
            self.icon(Icon::Book, 66, cy, 38, PRIMARY);
            self.left(
                "Explore VioletHue",
                111,
                cy,
                400,
                medium(self.size(28), INK),
            );
            self.icon(Icon::Forward, 644, cy, 28, MUTED);
            self.hit(R(20, cy - row_h / 2, W - 20, cy + row_h / 2), Action::Guide);
        }
        self.keys(
            a,
            dy,
            find || !matches!(intent, Intent::Empty | Intent::Invalid),
        );
    }
    fn keys<E: Engine>(&mut self, a: &Browser<E>, dy: i32, enabled: bool) {
        let top = KEYS_Y + dy;
        self.c.fill(R(0, top, W, H), 0xffdcdde6);
        self.hit(R(0, top, W, H), Action::Idle);
        let num = a.editor.numbers;
        let shift = a.editor.shift;
        let rows = match (num, shift) {
            (true, false) => ["1234567890", "-/:;()$&@", "_.,?!'#"],
            (true, true) => ["[]{}#%^*+=", "_\\|~<>€£¥", "\".,?!`&"],
            (false, true) => ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"],
            _ => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
        };
        let key = |ui: &mut Self,
                   x0: i32,
                   x1: i32,
                   row: i32,
                   label: &str,
                   sym: Option<Icon>,
                   key: Key,
                   style: u8| {
            let y = top + 17 + row * 120;
            let r = R(x0 + 5, y, x1 - 5, y + 98);
            let action = Action::Key(key);
            let held = ui.pressed(&action);
            let bg = if held {
                LILAC
            } else {
                match style {
                    0 => WHITE,
                    1 => 0xffbabdcd,
                    2 => PRIMARY,
                    3 => 0xffc5c5d2,
                    _ => 0xffd1c2ff,
                }
            };
            let ink = if held {
                PURPLE
            } else {
                match style {
                    2 => WHITE,
                    3 => 0xff656275,
                    4 => PURPLE,
                    _ => INK,
                }
            };
            let r = if held { r.inset(3) } else { r };
            ui.c.round_rect(r.offset(0, 2), 15., 0xffa6a8b6);
            ui.c.round_rect(r, 15., bg);
            let cx = (x0 + x1) / 2;
            if let Some(i) = sym {
                ui.icon(i, cx, y + 49, 43, ink);
            } else {
                let size = if label.chars().count() == 1 { 43 } else { 31 };
                ui.mid(label, cx, y + 48, r.width() - 4, regular(size, ink));
            }
            ui.hit(R(x0, y - 10, x1, y + 109), action);
        };
        for (row, letters) in rows.iter().enumerate() {
            let x = (W - 72 * letters.chars().count() as i32) / 2;
            for (n, ch) in letters.chars().enumerate() {
                let xx = x + 72 * n as i32;
                key(
                    self,
                    xx,
                    xx + 72,
                    row as i32,
                    &ch.to_string(),
                    None,
                    Key::Char(ch),
                    0,
                );
            }
        }
        key(
            self,
            0,
            94,
            2,
            if shift { "123" } else { "#+" },
            if num { None } else { Some(Icon::Shift) },
            Key::Shift,
            if shift { 4 } else { 1 },
        );
        key(self, W - 94, W, 2, "", Some(Icon::Erase), Key::Delete, 1);
        key(
            self,
            0,
            128,
            3,
            if num { "ABC" } else { "123" },
            None,
            Key::Numbers,
            1,
        );
        key(self, 128, 206, 3, "/", None, Key::Char('/'), 0);
        key(self, 206, 487, 3, "space", None, Key::Char(' '), 0);
        key(self, 487, 565, 3, ".", None, Key::Char('.'), 0);
        let label = if a.panel == Panel::Search {
            match address::classify(&a.editor.value) {
                Intent::Search(_) => "search",
                _ => "go",
            }
        } else if a.panel == Panel::Find {
            "next"
        } else if a.panel == Panel::Instance {
            "save"
        } else {
            "return"
        };
        key(
            self,
            565,
            W,
            3,
            label,
            None,
            Key::Enter,
            if enabled { 2 } else { 3 },
        );
    }
}
