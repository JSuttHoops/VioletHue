//! Interpret drag direction, movement thresholds, caret holds and keyboard routing.
use super::*;

impl<E: Engine> Browser<E> {
    pub fn pinch(&mut self, x: i32, y: i32, delta: f64) {
        #[cfg(feature = "media")]
        if self.player.is_some() {
            return;
        }
        if !self.focused
            || self.panel != Panel::Page
            || self.expanding_tab()
            || !self.viewport().contains(x, y)
        {
            return;
        }
        self.press = None;
        self.held = None;
        self.velocity = 0.;
        if self.can_zoom() && delta.is_finite() && delta.abs() > 0.001 {
            self.send(Request::Zoom(x, y - TOP, delta.clamp(-0.25, 0.25)));
        }
    }
    pub fn key(&mut self, k: Key) {
        if !self.focused {
            return;
        }
        #[cfg(feature = "media")]
        if let Some(player) = self.player.as_mut() {
            if player.key(k) {
                self.player = None;
            }
            self.dirty = true;
            return;
        }
        if k == Key::Escape {
            self.dismiss();
            return;
        }
        self.cursor_blink = self.now;
        self.toast = None;
        self.dirty = true;
        match self.panel {
            Panel::Search | Panel::Find | Panel::Instance => {
                if k == Key::Enter {
                    if self.panel == Panel::Search {
                        self.submit();
                    } else if self.panel == Panel::Instance {
                        if let Some(endpoint) = address::searx_endpoint(&self.editor.value) {
                            self.prefs.searx_endpoint = Some(endpoint);
                            self.prefs.provider = Some(Provider::SearXNG);
                            self.changed_prefs();
                            self.persist();
                            self.change(self.choose_from);
                        } else {
                            self.alert("Enter a valid HTTPS instance URL");
                        }
                    } else {
                        self.act(Action::Match(1));
                    }
                    return;
                }
                if k == Key::Paste {
                    if let Some(s) = &self.clipboard {
                        if self.panel == Panel::Instance {
                            self.editor.clear();
                        }
                        self.editor.insert(s);
                    }
                } else {
                    self.editor.key(k);
                }
                if self.panel == Panel::Find {
                    self.send(Request::Find(self.editor.value.clone(), 0));
                    if self.editor.value.is_empty()
                        && let Some(tab) = self.tabs.current_mut()
                    {
                        tab.find = None;
                    }
                }
            }
            Panel::Deck | Panel::Tabs => match k {
                Key::Left | Key::Up => self.center(self.deck.saturating_sub(1)),
                Key::Right | Key::Down => self.center(self.deck + 1),
                Key::Enter => self.act(Action::Center(self.deck)),
                Key::Delete => {
                    if let Some(t) = self.tabs.all.get(self.deck) {
                        self.act(Action::Close(t.id));
                    }
                }
                _ => {}
            },
            Panel::Page if self.tabs.active().is_none() => {
                if let Key::Char(ch) = k {
                    self.search(true);
                    self.editor.insert(&ch.to_string());
                } else if k == Key::Enter {
                    self.search(true);
                }
            }
            Panel::Page => match k {
                Key::Char(ch) => {
                    self.send(Request::Text(ch.to_string()));
                    self.editor.shift = false;
                }
                Key::Enter => self.send(Request::Key(2)),
                Key::Delete => self.send(Request::Key(1)),
                Key::Left => self.send(Request::Key(5)),
                Key::Right => self.send(Request::Key(6)),
                Key::Up => self.send(Request::Key(7)),
                Key::Down => self.send(Request::Key(8)),
                Key::Tab => self.send(Request::Key(4)),
                Key::Shift | Key::Numbers => self.editor.key(k),
                _ => {}
            },
            _ => {}
        }
    }

    pub(super) fn inspect_link(&mut self, x: i32, y: i32) {
        if let Some(id) = self.tabs.active()
            && self.panel == Panel::Page
            && self.viewport().contains(x, y)
        {
            self.inspecting = Some((id, self.now + 3000));
            self.send(Request::InspectLink(x, y - TOP));
        }
    }
    pub fn down(&mut self, x: i32, y: i32, stamp: u64) {
        self.inspecting = None;
        if !self.focused || y < TOP {
            return;
        }
        #[cfg(feature = "media")]
        if let Some(player) = self.player.as_mut() {
            player.down(x, y);
            self.dirty = true;
            return;
        }
        let action = self.hits.at(x, y);
        let repeat_at = if matches!(action, Action::Key(Key::Delete) | Action::Page) {
            self.now + 460
        } else {
            u64::MAX
        };
        self.press = Some(Press {
            action: action.clone(),
            start: (x, y),
            last: (x, y),
            stamp,
            moved: false,
            dx: 0.,
            speed: 0.,
            repeat_at,
            repeated: false,
        });
        self.velocity = 0.;
        if !matches!(action, Action::Page | Action::Idle | Action::Dismiss) {
            self.held = Some(action);
            self.dirty = true;
        }
    }

    pub fn drag(&mut self, x: i32, y: i32, stamp: u64) {
        #[cfg(feature = "media")]
        if let Some(player) = self.player.as_mut() {
            player.drag(x);
            self.dirty |= player.scrub.is_some();
            return;
        }
        let Some(mut p) = self.press.take() else {
            return;
        };
        let (dx, dy) = (x - p.start.0, y - p.start.1);
        if !p.moved && dx.abs().max(dy.abs()) < 14 {
            self.press = Some(p);
            return;
        }
        p.moved = true;
        self.inspecting = None;
        self.held = None;
        let delta = p.last.1 - y;
        let dt = stamp.saturating_sub(p.stamp).clamp(5, 100) as f32;
        if delta != 0 {
            p.speed = (0.35 * p.speed + 0.65 * delta as f32 / dt).clamp(-3.6, 3.6);
        }
        p.dx = dx as f32;
        if self.panel == Panel::Deck && p.start.1 < 1325 {
            let max = self.tabs.all.len().saturating_sub(1) as f32;
            let mut f = self.deck as f32 - p.dx / CARD_STEP as f32;
            if f < 0. {
                f *= 0.18;
            } else if f > max {
                f = max + (f - max) * 0.18;
            }
            self.slide = Glide::fixed(f.clamp(self.deck as f32 - 1., self.deck as f32 + 1.));
        } else if p.action == Action::Page && self.panel == Panel::Page {
            if dy.abs() > dx.abs() || p.start.0 > 48 {
                self.send(Request::Scroll(
                    x.clamp(0, W - 1),
                    (y - TOP).clamp(0, PAGE_H - 1),
                    p.last.0 - x,
                    delta,
                ));
                self.last_scroll = self.now;
            }
        } else if self.list_max > 0 {
            self.list_y = (self.list_y + delta).clamp(0, self.list_max);
        }
        p.last = (x, y);
        p.stamp = stamp;
        self.press = Some(p);
        self.dirty = true;
    }

    pub fn up(&mut self, x: i32, y: i32, stamp: u64) {
        #[cfg(feature = "media")]
        if let Some(player) = self.player.as_mut() {
            if player.up(x, y) {
                self.player = None;
            }
            self.dirty = true;
            return;
        }
        let Some(p) = self.press.take() else { return };
        self.held = None;
        self.dirty = true;
        // Some device drivers emit (0,0) on release, with the last real
        // coordinates on the preceding sample.
        let (x, y) = if (x, y) == (0, 0) { p.last } else { (x, y) };
        let (dx, dy) = (x - p.start.0, y - p.start.1);
        if p.moved || dx.abs().max(dy.abs()) >= 16 {
            if self.panel == Panel::Deck && p.start.1 < 1325 {
                let step = if dx.abs() > 65 && dx.abs() > dy.abs() {
                    -dx.signum()
                } else {
                    0
                };
                self.center((self.deck as i32 + step).max(0) as usize);
            } else if self.panel == Panel::Page && p.action == Action::Page {
                if p.start.0 <= 48 && dx > 130 && dy.abs() < dx / 2 {
                    self.traverse(-1);
                } else if stamp.saturating_sub(p.stamp) < 100
                    && !self.prefs.reduced_motion
                    && p.speed.abs() > 0.45
                {
                    self.velocity = p.speed;
                }
            } else if dy > 130
                && dy > dx.abs()
                && self.list_y == 0
                && self.panel != Panel::Page
                && p.start.1 < KEYS_Y
            {
                self.dismiss();
            }
            return;
        }
        if p.action == Action::Page {
            if self.viewport().contains(x, y) && self.panel == Panel::Page && !p.repeated {
                // A slow device can deliver down and up together before update().
                if stamp.saturating_sub(p.stamp) >= 460 {
                    self.inspect_link(x, y);
                } else {
                    self.send(Request::Tap(x, y - TOP));
                }
            }
        } else if matches!(p.action, Action::Caret(_)) {
            if let caret @ Action::Caret(_) = self.hits.at(x, y) {
                if stamp.saturating_sub(p.stamp) >= 460 {
                    self.act(Action::SelectAddress);
                } else {
                    self.act(caret);
                }
            }
        } else if !p.repeated && self.hits.at(x, y) == p.action {
            self.act(p.action);
        }
    }
}
