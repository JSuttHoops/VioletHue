//! Release inactive documents. The tab strip only needs the navigation
//! record. A sleeping tab must never be revived just to paint a preview.
use super::*;

impl<E: Engine> Browser<E> {
    /// Release the previous document before we select or allocate another.
    pub(super) fn release_page(&mut self, pending: Pending) -> bool {
        let Some(id) = self.live else { return true };
        if self.tabs.by_id(id).is_some_and(|t| t.protected_input) {
            self.paused = Some(id);
            self.pending = Some(pending);
            self.change(Panel::Pause);
            return false;
        }
        self.pause_view(id);
        true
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
            self.dirty = true;
        }
    }
}
