//! The C shim treats user_data as an opaque cookie. Give it a unique ID rather
//! than an address so a delayed callback cannot reference a freed Rust object.
use super::{Sink, State};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Deref;
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicUsize, Ordering};

type Target = RefCell<Sink>;

thread_local! {
    static TARGETS: RefCell<BTreeMap<usize, Weak<Target>>> = const { RefCell::new(BTreeMap::new()) };
}
static SEQUENCE: AtomicUsize = AtomicUsize::new(1);

pub(super) struct Subscription {
    key: usize,
    target: Rc<Target>,
}

impl Subscription {
    pub fn new() -> Self {
        let key = SEQUENCE
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("exhausted 64-bit view IDs");
        let target = Rc::new(RefCell::new(Sink::default()));
        TARGETS.with_borrow_mut(|map| map.insert(key, Rc::downgrade(&target)));
        Self { key, target }
    }
    pub fn state(&self) -> State {
        ptr::without_provenance_mut(self.key)
    }
    pub fn unsubscribe(&self) {
        let _ = TARGETS.try_with(|map| map.borrow_mut().remove(&self.key));
    }
}
impl Deref for Subscription {
    type Target = Target;
    fn deref(&self) -> &Self::Target {
        &self.target
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.unsubscribe();
    }
}

pub(super) fn with_sink(raw: State, notify: impl FnOnce(&mut Sink)) {
    // Release the registry borrow before the receiver can call back into it.
    let target = TARGETS.try_with(|map| map.borrow().get(&raw.addr()).and_then(Weak::upgrade));
    if let Ok(Some(cell)) = target
        && let Ok(mut sink) = cell.try_borrow_mut()
    {
        notify(&mut sink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_wrong_thread_and_reentrant_callbacks_are_inert() {
        let old = Subscription::new().state();
        let live = Subscription::new();
        assert_ne!(old, live.state());
        with_sink(old, |_| panic!("closed"));
        let id = live.key;
        std::thread::spawn(move || {
            with_sink(ptr::without_provenance_mut(id), |_| panic!("wrong thread"))
        })
        .join()
        .unwrap();
        with_sink(live.state(), |_| {
            with_sink(live.state(), |_| panic!("reentrant"));
        });
        live.unsubscribe();
        with_sink(live.state(), |_| panic!("removed"));
    }
}
