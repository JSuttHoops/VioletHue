//! Release inactive documents. The tab strip only needs the navigation
//! record. A sleeping tab must never be revived just to paint a preview.
use super::*;

impl<E: Engine> Browser<E> {
    pub(super) fn track_background_tabs(&mut self) {
        let active = self.tabs.active();
        for tab in &mut self.tabs.all {
            if active == Some(tab.id) || !self.live.contains(&tab.id) {
                tab.hidden_since = None;
            } else {
                tab.hidden_since.get_or_insert(self.now);
            }
        }
    }

    pub(super) fn sleep_inactive(&mut self, pressure: bool) {
        let active = self.tabs.active();
        // At most two live views on device. Recheck each candidate after
        // closing it, without allocating a collection on every frame.
        while let Some(id) = self.live.iter().copied().find(|&id| {
            if Some(id) == active || self.paused == Some(id) {
                return false;
            }
            self.tabs.by_id(id).is_some_and(|tab| {
                // A page can autofocus an empty field. Only actual user
                // edits need a live document after the grace period.
                !tab.protected_input
                    && tab.hidden_since.is_some_and(|since| {
                        pressure || self.now.saturating_sub(since) >= TAB_SLEEP_MS
                    })
            })
        }) {
            self.pause_view(id);
        }
    }

    pub(super) fn pause_view(&mut self, id: Id) {
        self.detach_view(id);
        self.engine.pause(id);
        if let Some(t) = self.tabs.by_id_mut(id) {
            if !matches!(t.status, Status::Stopped | Status::Failed(_)) {
                t.status = Status::Paused;
            }
            t.history_flags = None;
            t.icon = None;
            t.find = None;
            t.protected_input = false;
            t.hidden_since = None;
            self.dirty = true;
        }
    }
}
