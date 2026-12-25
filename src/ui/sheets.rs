use super::*;

impl Ui<'_> {
    pub(super) fn surface(&mut self, top: i32, solid: bool) {
        let r = R(0, top, W, H + 66);
        let sample = self.c.get(W / 2, (top + 21).min(H - 1));
        let fill = if solid {
            PAPER
        } else {
            mix(PAPER, sample, 0.046)
        };
        self.c
            .round_rect_alpha(r.offset(0, -9), 66., 0xff39304a, 0.045);
        self.c.round_rect(r, 66., fill);
        self.hit(r, Action::Idle);
    }
    pub(super) fn menu<E: Engine>(&mut self, a: &Browser<E>) {
        let Some(tab) = a.tabs.current() else { return };
        let top = 1056 + ((1. - a.sheet.value(a.now)) * 255.) as i32;
        if E::FULL && tab.current().offline.is_none() && !tab.protected_input {
            self.surface(top - 110, a.prefs.solid_sheets);
            let row = R(25, top - 82, W - 25, top + 8);
            self.c.round_rect(row, 45., LILAC);
            let title = if tab.lightweight {
                "Return to automatic mode"
            } else {
                "Use lightweight mode"
            };
            self.mid(
                title,
                W / 2,
                top - 37,
                W - 92,
                medium(self.size(28), PRIMARY),
            );
            self.hit(row, Action::ToggleEngine);
        } else {
            self.surface(top, a.prefs.solid_sheets);
        }
        let y = top + 77;
        self.c.round_rect(R(25, y - 47, W - 25, y + 47), 47., FIELD);
        let color = |ok: bool| if ok { INK } else { FAINT };
        self.button(Icon::Back, 68, y, 40, color(tab.back()), Action::Back);
        self.button(
            Icon::Forward,
            147,
            y,
            40,
            color(tab.forward()),
            Action::Forward,
        );
        let origin = address::host(tab.url());
        self.host_label(
            &origin,
            199,
            525,
            y,
            self.size(25),
            if tab.url().starts_with("http:") {
                RED
            } else {
                INK
            },
        );
        self.hit(R(191, y - 46, 530, y + 46), Action::Info);
        let pinned = a.prefs.pinned(tab.url());
        self.button(
            if pinned { Icon::Starred } else { Icon::Star },
            570,
            y,
            42,
            if pinned { PRIMARY } else { INK },
            Action::Save,
        );
        self.button(
            if tab.loading() {
                Icon::Stop
            } else {
                Icon::Reload
            },
            651,
            y,
            42,
            INK,
            Action::Reload,
        );
        let readable = tab.status == Status::Ready && a.engine.reader_available(tab.id);
        let first = if readable && tab.current().reader_scroll.is_some() {
            (Icon::Globe, "Web page", Action::Reader)
        } else {
            (Icon::Book, "Reader", Action::Reader)
        };
        let second = if E::CAN_FIND {
            (Icon::Find, "Find", Action::Find)
        } else {
            (Icon::Info, "Page info", Action::Info)
        };
        let actions = [
            first,
            second,
            (Icon::Link, "Copy link", Action::Copy),
            (Icon::Plus, "New tab", Action::New),
        ];
        for (i, (icon, text, act)) in actions.into_iter().enumerate() {
            let x = 101 + 173 * i as i32;
            let cy = top + 236;
            let tile = R(x - 75, cy - 75, x + 75, cy + 75);
            let enabled = act != Action::Reader || readable;
            let pressed = enabled && self.pressed(&act);
            self.c.round_rect(
                tile,
                42.,
                if !enabled {
                    0xffefeff3
                } else if pressed {
                    LILAC
                } else {
                    0xffe8e7ec
                },
            );
            self.icon(
                icon,
                x,
                cy,
                51,
                if pressed { PRIMARY } else { color(enabled) },
            );
            self.mid(
                text,
                x,
                cy + 110,
                164,
                medium(self.size(24), color(enabled)),
            );
            if enabled {
                self.hit(R(x - 83, cy - 79, x + 83, cy + 142), act);
            }
        }
        let ct = a.tabs.all.len();
        let title = format!("{ct} {}", if ct == 1 { "tab" } else { "tabs" });
        for (x, label, icon, act) in [
            (189, title.as_str(), Icon::Tabs, Action::Deck),
            (531, "Settings", Icon::Gear, Action::Settings),
        ] {
            let cy = top + 453;
            let r = R(x - 164, cy - 44, x + 164, cy + 44);
            self.c
                .round_rect(r, 44., if self.pressed(&act) { LILAC } else { FIELD });
            let w = self.f.medium(self.size(28) as f32).width(label);
            self.icon(icon, x - w / 2 - 8, cy, 36, INK);
            self.left(
                label,
                x - w / 2 + 22,
                cy,
                w + 12,
                medium(self.size(28), INK),
            );
            self.hit(r, act);
        }
    }

    pub(super) fn sheet<E: Engine>(&mut self, a: &Browser<E>) {
        let (title, height) = match a.panel {
            Panel::Navigation => (
                "Site navigation",
                (a.site_links.as_deref().unwrap_or_default().len() as i32 * 108 + 218)
                    .clamp(440, 1298),
            ),
            Panel::Tabs => (
                "Tabs",
                (a.tabs.all.len() as i32 * 142 + 286).clamp(525, 1298),
            ),
            Panel::Pins => (
                "Pins",
                (a.prefs.pins.len() as i32 * 142 + 276).clamp(492, 1298),
            ),
            Panel::Settings => (
                "Settings",
                if a.prefs.pins.is_empty() { 1264 } else { 1368 },
            ),
            Panel::Shield => ("Ad blocking", 1216),
            Panel::Providers => ("Search engine", 702),
            Panel::Clear => ("Clear pins?", 530),
            Panel::Pin => ("Save to pins", 834),
            Panel::Link => ("Link", 700),
            Panel::Pause => ("Pause a tab?", 642),
            Panel::Info => ("Page info", if a.can_zoom() { 830 } else { 720 }),
            _ => return,
        };
        let address = match a.panel {
            Panel::Pin => a.recent_pin.as_ref().map(|pin| pin.url.as_str()),
            Panel::Link => a.link_target.as_deref(),
            Panel::Info => a.tabs.current().map(Tab::url),
            _ => None,
        };
        let size = self.size(25);
        let lines = address
            .map(|url| wrap(&self.f.regular(size as f32), url, 584))
            .unwrap_or_default();
        // One to four address lines. Keep actions anchored at the thumb,
        // even as the header slides up to fit a longer or enlarged address.
        let shorten = match lines.len() {
            1..=3 => (4 - lines.len() as i32) * 39,
            _ => 0,
        };
        let top = H - height + shorten + ((1. - a.sheet.value(a.now)) * 240.) as i32;
        self.surface(top, a.prefs.solid_sheets);
        self.c
            .round_rect(R(322, top + 19, 398, top + 26), 4., 0xffd4d0db);
        self.left(title, 43, top + 96, 568, medium(self.size(39), INK));
        self.c.circle(642., (top + 94) as f32, 37., FIELD);
        self.button(Icon::Close, 642, top + 94, 34, INK, Action::Dismiss);
        match a.panel {
            Panel::Settings => self.settings(a, top, height),
            Panel::Shield => self.shield(a, top),
            Panel::Navigation => self.navigation(a, top),
            Panel::Tabs | Panel::Pins => self.list(a, top),
            Panel::Providers => {
                for (i, p) in Provider::ALL.into_iter().enumerate() {
                    let y = top + 213 + i as i32 * 125;
                    let selected = a.prefs.provider == Some(p);
                    let action = Action::Provider(p);
                    let row = R(26, y - 59, W - 26, y + 59);
                    if selected || self.pressed(&action) {
                        self.c.round_rect(row, 33., LILAC);
                    }
                    self.hit(row, action);
                    if selected {
                        self.icon(Icon::Check, 73, y, 39, PRIMARY);
                    } else {
                        self.c.circle(73., y as f32, 15., RULE);
                        self.c.circle(73., y as f32, 12., PAPER);
                    }
                    let host;
                    let subtitle = match p {
                        Provider::DuckDuckGo => "Works without JavaScript",
                        Provider::Brave => "Results may be limited",
                        Provider::SearXNG => {
                            host = a.prefs.searx_endpoint.as_deref().map(address::host);
                            host.as_deref().unwrap_or("Add an instance")
                        }
                    };
                    self.left(
                        p.name(),
                        118,
                        y - 21,
                        460,
                        medium(self.size(30), if selected { PURPLE } else { INK }),
                    );
                    self.left(subtitle, 118, y + 23, 500, regular(self.size(23), MUTED));
                    if p == Provider::SearXNG {
                        self.icon(Icon::Forward, 643, y, 31, PRIMARY);
                    }
                }
                let link = R(87, top + 525, W - 87, top + 602);
                if self.pressed(&Action::InstanceDirectory) {
                    self.c.round_rect(link, 36., LILAC);
                }
                self.mid(
                    "Need an instance? Click here!",
                    W / 2,
                    top + 563,
                    540,
                    medium(self.size(26), PURPLE),
                );
                self.hit(link, Action::InstanceDirectory);
                self.mid(
                    "Suggestions come from your tabs and pins.",
                    W / 2,
                    top + 648,
                    W - 56,
                    regular(25, MUTED),
                );
            }
            Panel::Clear => {
                self.left(
                    "Remove all pins and offline articles?",
                    44,
                    top + 194,
                    636,
                    regular(self.size(29), INK),
                );
                self.left(
                    "Your open tabs will stay where they are.",
                    44,
                    top + 247,
                    636,
                    regular(self.size(27), MUTED),
                );
                self.confirm(top + 402, "Clear pins", Action::ConfirmClear, RED);
            }
            Panel::Pause => {
                if let Some(t) = a.paused.and_then(|id| a.tabs.by_id(id)) {
                    self.badge(Some(t), t.url(), &t.label(), 71, top + 201, 49);
                    self.left(&t.label(), 121, top + 201, 552, medium(self.size(31), INK));
                }
                for (i, s) in [
                    "You edited a form on this page.",
                    "This page will reload when you return.",
                    "Your unsaved text will be lost.",
                ]
                .iter()
                .enumerate()
                {
                    self.left(
                        s,
                        44,
                        top + 290 + i as i32 * 49,
                        630,
                        regular(self.size(27), MUTED),
                    );
                }
                self.confirm(top + 513, "Pause tab", Action::ConfirmPause, PRIMARY);
            }
            Panel::Pin | Panel::Info | Panel::Link => {
                let pin = a.panel == Panel::Pin;
                let link = a.panel == Panel::Link;
                let Some(t) = a.tabs.current() else { return };
                let Some(url) = address else { return };
                let title = if pin {
                    let Some(p) = &a.recent_pin else { return };
                    p.title.clone()
                } else if link {
                    address::host(url)
                } else {
                    t.label()
                };
                self.badge(
                    (!link && t.url() == url).then_some(t),
                    url,
                    &title,
                    71,
                    top + 197,
                    46,
                );
                if link {
                    let right = 121 + self.f.medium(self.size(30) as f32).width(&title).min(543);
                    self.host_label(
                        &title,
                        121,
                        right,
                        top + 197,
                        self.size(30),
                        if url.starts_with("http:") { RED } else { INK },
                    );
                } else {
                    self.left(&title, 121, top + 197, 558, medium(self.size(30), INK));
                }
                let bottom = top + 469 - shorten;
                self.c.round_rect(R(32, top + 253, 688, bottom), 32., SOFT);
                self.list_max = (lines.len() as i32 * 39 - 176).max(0);
                self.c.set_clip(R(53, top + 273, 669, bottom - 19));
                for (i, line) in lines.iter().enumerate() {
                    let first = if self.list_max == 0 { 301 } else { 292 };
                    let y = top + first + i as i32 * 39 - a.list_y;
                    if (top + 248..bottom + 9).contains(&y) {
                        self.left(line, 63, y, 596, regular(size, INK));
                    }
                }
                self.c.reset_clip();
                if self.list_max > 0 {
                    self.scrollbar(top + 273, bottom - 19, a.list_y);
                }
                let top = top - shorten;
                if link {
                    self.pill(
                        R(32, top + 516, 304, top + 616),
                        "Copy link",
                        FIELD,
                        INK,
                        Action::Copy,
                    );
                    self.pill(
                        R(322, top + 516, 688, top + 616),
                        "Open in new tab",
                        PRIMARY,
                        WHITE,
                        Action::OpenLink,
                    );
                } else if pin {
                    let y = top + 554;
                    let available = a.can_download();
                    let on = available && a.download;
                    let r = R(32, y - 65, 688, y + 65);
                    let progress = if available {
                        a.download_slide.value(a.now)
                    } else {
                        0.
                    };
                    if available {
                        self.hit(r, Action::ToggleDownload);
                        self.c.round_rect(r, 30., mix(PAPER, LILAC, progress));
                    }
                    self.icon(
                        Icon::Book,
                        80,
                        y,
                        39,
                        if available { PRIMARY } else { MUTED },
                    );
                    self.left(
                        "Download article",
                        125,
                        y - 22,
                        430,
                        medium(self.size(29), if available { INK } else { MUTED }),
                    );
                    self.left(
                        if available {
                            "Text and links for offline reading"
                        } else {
                            "Reader unavailable on this page"
                        },
                        125,
                        y + 22,
                        440,
                        regular(self.size(23), MUTED),
                    );
                    let color = if available {
                        mix(0xffcbc8d4, PRIMARY, progress)
                    } else {
                        RULE
                    };
                    self.c.round_rect(R(575, y - 28, 675, y + 28), 28., color);
                    self.c.circle(603. + progress * 44., y as f32, 22., WHITE);
                    self.confirm(
                        top + 700,
                        if on { "Pin and download" } else { "Save pin" },
                        Action::ConfirmPin,
                        PRIMARY,
                    );
                } else {
                    let desc = if address::local(url).is_some() {
                        "Bundled page · On device"
                    } else if url.starts_with("http:") {
                        "HTTP · Unencrypted"
                    } else {
                        "HTTPS address"
                    };
                    self.left(
                        desc,
                        46,
                        top + 516,
                        626,
                        medium(
                            self.size(27),
                            if url.starts_with("http:") { RED } else { MUTED },
                        ),
                    );
                    self.pill(
                        R(34, top + 575, 348, top + 671),
                        "Edit address",
                        LILAC,
                        PURPLE,
                        Action::Edit,
                    );
                    self.pill(
                        R(368, top + 575, 686, top + 671),
                        "Copy link",
                        SOFT,
                        INK,
                        Action::Copy,
                    );
                    if a.can_zoom() {
                        self.pill(
                            R(34, top + 688, 348, top + 781),
                            "Zoom out",
                            SOFT,
                            INK,
                            Action::Zoom(-1),
                        );
                        self.pill(
                            R(368, top + 688, 686, top + 781),
                            "Zoom in",
                            SOFT,
                            INK,
                            Action::Zoom(1),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    fn confirm(&mut self, y: i32, title: &str, act: Action, color: Color) {
        self.pill(
            R(36, y - 50, 338, y + 50),
            "Cancel",
            FIELD,
            INK,
            Action::Dismiss,
        );
        self.pill(R(356, y - 50, 684, y + 50), title, color, WHITE, act);
    }
    fn row(
        &mut self,
        y: i32,
        icon: Icon,
        title: &str,
        value: &str,
        action: Action,
        switch: Option<bool>,
    ) {
        let r = R(28, y - 52, W - 28, y + 52);
        let ink = if action == Action::Clear { RED } else { INK };
        if self.pressed(&action) {
            self.c.round_rect(r, 25., LILAC);
        }
        self.icon(icon, 69, y, 40, if ink == RED { RED } else { PRIMARY });
        let w = if value.is_empty() { 446 } else { 312 };
        self.left(title, 117, y, w, medium(self.size(29), ink));
        if matches!(action, Action::Pref(_) | Action::ToggleProtection(_)) {
            self.toggle(y, switch.unwrap_or(false), true);
        } else if switch == Some(true) {
            self.icon(Icon::Check, 646, y, 36, PRIMARY);
        } else {
            let w = self.f.regular(26.).width(value).min(226);
            self.left(value, 615 - w, y, w + 3, regular(26, MUTED));
            self.icon(Icon::Forward, 651, y, 26, FAINT);
        }
        self.hit(r, action);
    }
    fn shield<E: Engine>(&mut self, a: &Browser<E>, top: i32) {
        let policy = a.prefs.protection;
        self.row(
            top + 203,
            Icon::Shield,
            "Enable blocking",
            "",
            Action::ToggleProtection(Filter::Master),
            Some(policy.enabled),
        );
        self.c.fill(R(43, top + 271, W - 43, top + 273), RULE);
        let site = a
            .tabs
            .current()
            .filter(|t| t.current().offline.is_none())
            .and_then(|t| crate::address::site(t.url()));
        if let Some(host) = site {
            let action = Action::ToggleSite(host.clone());
            let enabled = policy.enabled && !a.prefs.allowed_sites.contains(&host);
            let r = R(28, top + 278, W - 28, top + 394);
            if policy.enabled {
                if self.pressed(&action) {
                    self.c.round_rect(r, 25., LILAC);
                }
                self.hit(r, action);
            }
            self.left(
                "Block on this site",
                46,
                top + 314,
                508,
                medium(self.size(30), if policy.enabled { INK } else { MUTED }),
            );
            self.left(&host, 46, top + 361, 511, regular(self.size(23), MUTED));
            self.toggle(top + 337, enabled, policy.enabled);
        } else {
            self.mid(
                "Open a website to change its exception.",
                W / 2,
                top + 337,
                W - 66,
                regular(self.size(24), MUTED),
            );
        }
        let options = [
            (
                Filter::Ads,
                "Ad requests",
                "Block ad hosts, images and styles.",
                policy.ads,
            ),
            (
                Filter::Trackers,
                "Trackers",
                "Block known analytics and tracking pixels.",
                policy.trackers,
            ),
            (
                Filter::Redirects,
                "Ad redirects",
                "Stop links and redirects to known ad hosts.",
                policy.redirects,
            ),
            (
                Filter::CleanLinks,
                "Clean links",
                "Remove tracking tags such as utm_source.",
                policy.clean_links,
            ),
            (
                Filter::Cosmetic,
                "Hide ad spaces",
                "Remove marked ad slots before layout.",
                policy.cosmetic,
            ),
        ];
        for (i, (option, title, explanation, enabled)) in options.into_iter().enumerate() {
            let y = top + 457 + i as i32 * 116;
            let r = R(28, y - 55, W - 28, y + 55);
            let action = Action::ToggleProtection(option);
            if policy.enabled {
                if self.pressed(&action) {
                    self.c.round_rect(r, 25., LILAC);
                }
                self.hit(r, action);
            }
            self.left(
                title,
                46,
                y - 23,
                508,
                medium(self.size(30), if policy.enabled { INK } else { MUTED }),
            );
            self.left(explanation, 46, y + 24, 511, regular(self.size(22), MUTED));
            self.toggle(y, enabled, policy.enabled);
        }
        self.c.fill(R(43, top + 986, W - 43, top + 988), RULE);
        let blocked = a.engine.blocked_count();
        let count = if blocked == 1 {
            "1 block recorded this session".to_string()
        } else {
            format!("{blocked} blocks recorded this session")
        };
        self.mid(
            &count,
            W / 2,
            top + 1051,
            W - 66,
            medium(self.size(26), PURPLE),
        );
        let hint = if policy.enabled {
            "Reload open pages to apply changes."
        } else {
            "Off for all sites. Your choices are saved."
        };
        self.mid(
            hint,
            W / 2,
            top + 1112,
            W - 66,
            regular(self.size(25), MUTED),
        );
    }

    fn toggle(&mut self, y: i32, on: bool, enabled: bool) {
        let color = if !enabled {
            RULE
        } else if on {
            PRIMARY
        } else {
            0xffcbc8d4
        };
        self.c.round_rect(R(575, y - 28, 675, y + 28), 28., color);
        self.c
            .circle(if on { 647. } else { 603. }, y as f32, 22., WHITE);
    }

    fn settings<E: Engine>(&mut self, a: &Browser<E>, top: i32, height: i32) {
        let p = &a.prefs;
        self.row(
            top + 207,
            Icon::Search,
            "Search engine",
            p.provider.map_or("Choose", Provider::name),
            Action::Providers,
            None,
        );
        self.row(
            top + 310,
            Icon::Star,
            "Saved pins",
            &p.pins.len().to_string(),
            Action::Pins,
            None,
        );
        self.row(
            top + 414,
            Icon::Shield,
            "Ad blocking",
            if p.protection.enabled { "On" } else { "Off" },
            Action::Shield,
            None,
        );
        self.c.fill(R(43, top + 474, W - 43, top + 476), RULE);
        for (i, (label, pref, value, icon)) in [
            ("Reduce motion", Pref::Motion, p.reduced_motion, Icon::Pause),
            ("Solid sheets", Pref::Solid, p.solid_sheets, Icon::Eye),
            ("Larger labels", Pref::Larger, p.larger_text, Icon::ZoomIn),
        ]
        .into_iter()
        .enumerate()
        {
            self.row(
                top + 541 + i as i32 * 105,
                icon,
                label,
                "",
                Action::Pref(pref),
                Some(value),
            );
        }
        self.c.fill(R(43, top + 816, W - 43, top + 818), RULE);
        self.row(
            top + 879,
            Icon::Book,
            "Explore VioletHue",
            "",
            Action::Guide,
            None,
        );
        self.row(
            top + 981,
            Icon::Globe,
            "Use flower on Home",
            "",
            Action::InstallFlower,
            None,
        );
        self.row(
            top + 1085,
            Icon::Home,
            "Violet Home",
            "",
            Action::Home,
            None,
        );
        if !p.pins.is_empty() {
            self.row(
                top + 1189,
                Icon::Trash,
                "Clear pins",
                "",
                Action::Clear,
                None,
            );
        }
        self.mid(
            &format!("VioletHue {}   ·   {}", env!("CARGO_PKG_VERSION"), E::NAME),
            W / 2,
            top + height - 74,
            W - 58,
            regular(self.size(23), MUTED),
        );
    }
    fn scrollbar(&mut self, top: i32, bottom: i32, y: i32) {
        let h = bottom - top;
        let bar = (h * h / (self.list_max + h)).max(25);
        let pos = top + (h - bar) * y / self.list_max.max(1);
        self.c
            .round_rect(R(W - 25, pos, W - 19, pos + bar), 3., FAINT);
    }
    fn navigation<E: Engine>(&mut self, a: &Browser<E>, top: i32) {
        let links = a.site_links.as_deref().unwrap_or_default();
        let first = top + 158;
        let bottom = H - 60;
        self.list_max = (links.len() as i32 * 108 - (bottom - first)).max(0);
        self.c.set_clip(R(0, first, W, bottom));
        for (i, (label, url)) in links.iter().enumerate() {
            let y = first + 54 + i as i32 * 108 - a.list_y;
            if y + 54 <= first || y - 54 >= bottom {
                continue;
            }
            let action = Action::SiteLink(i);
            if self.pressed(&action) {
                self.c.round_rect(R(23, y - 52, W - 23, y + 52), 26., LILAC);
            }
            self.left(label, 46, y - 18, 554, medium(self.size(30), INK));
            self.left(
                &address::host(url),
                46,
                y + 22,
                554,
                regular(self.size(22), MUTED),
            );
            self.icon(Icon::Forward, 646, y, 27, PRIMARY);
            self.hit(
                R(23, (y - 54).max(first), W - 23, (y + 54).min(bottom)),
                action,
            );
        }
        self.c.reset_clip();
        if self.list_max > 0 {
            self.scrollbar(first, bottom, a.list_y);
        }
    }

    fn list<E: Engine>(&mut self, a: &Browser<E>, top: i32) {
        let tabs = a.panel == Panel::Tabs;
        let count = if tabs {
            a.tabs.all.len()
        } else {
            a.prefs.pins.len()
        };
        let first = top + 158;
        let bottom = H - 161;
        self.list_max = (count as i32 * 139 - (bottom - first)).max(0);
        if count == 0 {
            self.mid(
                "No pins yet",
                W / 2,
                first + 34,
                W - 60,
                medium(self.size(32), INK),
            );
            self.mid(
                "Tap the star in the page menu to save a link.",
                W / 2,
                first + 92,
                W - 68,
                regular(self.size(24), MUTED),
            );
        }
        self.c.set_clip(R(0, first, W, bottom));
        for i in 0..count {
            let y = first + 69 + i as i32 * 139 - a.list_y;
            if y < first - 69 || y > bottom + 69 {
                continue;
            }
            let t = if tabs { a.tabs.all.get(i) } else { None };
            let (url, title, pick, close) = if let Some(t) = t {
                (t.url(), t.label(), Action::Pick(t.id), Action::Close(t.id))
            } else {
                let p = &a.prefs.pins[i];
                (
                    p.url.as_str(),
                    address::display_title(&p.title, &p.url),
                    Action::OpenPin(p.url.clone()),
                    Action::Remove(p.url.clone()),
                )
            };
            let current = t.is_some_and(|t| a.tabs.active() == Some(t.id));
            if current {
                self.c.round_rect(R(23, y - 64, 696, y + 64), 30., LILAC);
            }
            self.badge(t, url, &title, 75, y, 47);
            self.left(&title, 124, y - 22, 442, medium(self.size(29), INK));
            let state = if t.map_or_else(
                || a.prefs.pins[i].offline.is_some(),
                |t| t.current().offline.is_some(),
            ) {
                "Offline · "
            } else if t.is_some_and(|t| t.status == Status::Paused) {
                "Paused · "
            } else if current {
                "Current · "
            } else {
                ""
            };
            self.left(
                &format!("{}{}", state, address::host(url)),
                124,
                y + 24,
                456,
                regular(self.size(24), MUTED),
            );
            self.hit(R(22, y - 68, 582, y + 68), pick);
            self.button(
                if tabs { Icon::Close } else { Icon::Starred },
                638,
                y,
                37,
                if tabs { MUTED } else { PRIMARY },
                close,
            );
        }
        self.c.reset_clip();
        if self.list_max > 0 {
            self.scrollbar(first, bottom, a.list_y);
        }
        if tabs {
            self.pill(
                R(31, H - 141, 343, H - 47),
                "Saved pins",
                FIELD,
                INK,
                Action::Pins,
            );
            self.pill(
                R(362, H - 141, 689, H - 47),
                "New tab",
                PRIMARY,
                WHITE,
                Action::New,
            );
        } else {
            self.pill(
                R(31, H - 141, 343, H - 47),
                "Settings",
                FIELD,
                INK,
                Action::Settings,
            );
            self.pill(
                R(362, H - 141, 689, H - 47),
                "New tab",
                PRIMARY,
                WHITE,
                Action::New,
            );
        }
    }
}

fn wrap(f: &engine::violet::Face, s: &str, w: i32) -> Vec<String> {
    let mut out = vec![];
    let mut line = String::new();
    for ch in s.chars() {
        line.push(ch);
        if f.width(&line) > w {
            line.pop();
            out.push(std::mem::take(&mut line));
            line.push(ch);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}
