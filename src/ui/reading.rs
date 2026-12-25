use super::*;
use crate::reading::{Reading, Size, Spacing, Theme, Typeface};

impl Ui<'_> {
    pub(super) fn reading_bar<E: Engine>(&mut self, a: &Browser<E>, tab: &Tab) {
        let p = a.prefs.reading.theme.palette();
        self.c.fill(R(0, BOTTOM, W, H), p.paper);
        self.c
            .fill(R(0, BOTTOM, W, BOTTOM + 4), mix(p.paper, p.text, 0.10));
        let progress = a.engine.reading_progress(tab.id);
        self.c.fill(
            R(0, BOTTOM, (progress * W as f32) as i32, BOTTOM + 4),
            p.accent,
        );
        let y = BOTTOM + 70;
        let offline = tab.current().offline.is_some();
        if offline {
            self.button(Icon::Globe, 56, y, 38, p.accent, Action::Reader);
        } else {
            self.button(Icon::Close, 56, y, 36, p.text, Action::Reader);
        }
        let aa = R(109, y - 43, 221, y + 43);
        self.c.round_rect(
            aa,
            43.,
            mix(
                p.paper,
                p.accent,
                if self.pressed(&Action::Appearance) {
                    0.25
                } else {
                    0.11
                },
            ),
        );
        self.mid("Aa", 165, y, 108, medium(35, p.accent));
        self.hit(aa, Action::Appearance);
        let host = if offline {
            "Offline".into()
        } else if address::local(tab.url()).is_some() {
            "VioletHue".into()
        } else {
            address::host(tab.url())
        };
        self.host_label(
            &host,
            239,
            497,
            y,
            self.size(24),
            if tab.url().starts_with("http:") {
                RED
            } else {
                p.muted
            },
        );
        self.hit(R(232, y - 45, 503, y + 45), Action::Edit);
        self.button(Icon::Tabs, 561, y, 46, p.text, Action::Deck);
        self.mid(
            &a.tabs.all.len().to_string(),
            565,
            y - 4,
            28,
            medium(17, p.text),
        );
        self.button(Icon::Dots, 664, y, 48, p.text, Action::Menu);
    }

    pub(super) fn appearance<E: Engine>(&mut self, a: &Browser<E>) {
        let current = a.prefs.reading;
        let p = current.theme.palette();
        let top = H - 763 + ((1. - a.sheet.value(a.now)) * 190.) as i32;
        let panel = mix(p.paper, p.text, 0.055);
        let inset = mix(panel, p.text, 0.063);
        let surface = R(0, top, W, H + 70);
        self.c
            .round_rect_alpha(surface.offset(0, -7), 56., 0xff14101c, 0.09);
        self.c.round_rect(surface, 56., panel);
        self.hit(surface, Action::Idle);
        self.c
            .round_rect(R(322, top + 16, 398, top + 23), 4., mix(panel, p.text, 0.2));
        self.left(
            "Reading style",
            42,
            top + 86,
            390,
            medium(self.size(37), p.text),
        );
        self.mid("Reset", 510, top + 86, 132, medium(self.size(26), p.accent));
        self.hit(
            R(438, top + 40, 580, top + 130),
            Action::SetReading(Reading::default()),
        );
        self.c.circle(642., (top + 86) as f32, 37., inset);
        self.button(Icon::Close, 642, top + 86, 33, p.text, Action::Dismiss);

        for (i, (theme, name)) in Theme::ALL.into_iter().enumerate() {
            let sample = theme.palette();
            let cx = 117 + i as i32 * 162;
            let cy = top + 208;
            let r = R(cx - 71, cy - 59, cx + 71, cy + 59);
            let action = Action::SetReading(Reading { theme, ..current });
            let selected = current.theme == theme;
            self.c.round_rect(
                r,
                29.,
                if selected {
                    p.accent
                } else {
                    mix(panel, p.text, 0.16)
                },
            );
            self.c
                .round_rect(r.inset(if selected { 5 } else { 2 }), 25., sample.paper);
            self.mid("Aa", cx, cy, 134, medium(41, sample.text));
            self.mid(
                name,
                cx,
                top + 300,
                150,
                medium(self.size(24), if selected { p.accent } else { p.muted }),
            );
            self.hit(R(cx - 79, cy - 67, cx + 79, cy + 118), action);
        }

        let y = top + 408;
        self.c.round_rect(R(36, y - 54, W - 36, y + 54), 32., inset);
        for (i, (face, name)) in [
            (Typeface::Serif, "Source Serif"),
            (Typeface::Inter, "Inter"),
            (Typeface::Go, "Go"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 36 + i as i32 * 216;
            let r = R(x, y - 54, x + 216, y + 54);
            let active = current.face == face;
            if active {
                self.c.round_rect(r.inset(7), 26., p.paper);
            }
            let font = face.fonts().medium(self.size(29) as f32);
            font.centered(
                self.c,
                name,
                x,
                x + 216,
                y + (font.ascent() + font.descent()) / 2,
                if active { p.accent } else { p.text },
            );
            self.hit(r, Action::SetReading(Reading { face, ..current }));
        }

        let y = top + 534;
        self.left("Text size", 43, y, 192, medium(self.size(27), p.text));
        for (i, size) in Size::ALL.into_iter().enumerate() {
            let x = 278 + i as i32 * 90;
            let selected = current.size == size;
            if selected {
                self.c.circle(x as f32, y as f32, 39., p.accent);
            }
            self.mid(
                "A",
                x,
                y,
                82,
                medium(
                    i32::from(size.px()) * 2 - 5,
                    if selected { p.paper } else { p.text },
                ),
            );
            self.hit(
                R(x - 45, y - 52, x + 45, y + 52),
                Action::SetReading(Reading { size, ..current }),
            );
        }
        self.c.fill(R(43, top + 598, 677, top + 600), inset);
        let y = top + 664;
        self.left("Line spacing", 43, y, 249, medium(self.size(27), p.text));
        for (i, spacing) in [Spacing::Tight, Spacing::Normal, Spacing::Airy]
            .into_iter()
            .enumerate()
        {
            let x = 350 + i as i32 * 132;
            let r = R(x - 60, y - 45, x + 60, y + 45);
            let selected = current.spacing == spacing;
            self.c
                .round_rect(r, 26., if selected { p.paper } else { inset });
            let gap = 10 + 6 * i as i32;
            for ty in [y - gap, y, y + gap] {
                self.c.round_rect(
                    R(x - 29, ty - 2, x + 29, ty + 2),
                    2.,
                    if selected { p.accent } else { p.muted },
                );
            }
            self.hit(r, Action::SetReading(Reading { spacing, ..current }));
        }
    }
}
