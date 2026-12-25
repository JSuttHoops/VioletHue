//! One LibWebView loop and at most one script document. Native handles,
//! subscriptions and callbacks never cross threads. A new reply channel per
//! view also isolates late events when the same tab is restored.
use super::super::ScriptState;
use super::filters::Filters;
use super::{Frame, Id, Ladybird, Message, Request};
use engine::violet::{Canvas, Rect};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender, SyncSender, TryRecvError},
};
use std::time::Duration;

const FAILED: &str = "Reopen VioletHue to restart Ladybird";
type Surface = Arc<Mutex<Frame>>;

enum Control {
    Open(
        Id,
        i32,
        Surface,
        Receiver<Request>,
        SyncSender<Vec<(Id, Message)>>,
    ),
    Remove(Id, bool),
    Trim,
    Policy(Filters),
}

struct Slot {
    id: Id,
    h: i32,
    visible: bool,
    focused: bool,
    pending: Option<Request>,
    frame: Surface,
    input: Option<SyncSender<Request>>,
    events: Option<Receiver<Vec<(Id, Message)>>>,
    error: Option<&'static str>,
}

#[derive(Default)]
pub(in crate::web) struct Scripts {
    pub(in crate::web) state: ScriptState,
    control: Option<Sender<Control>>,
    thread: Option<std::thread::JoinHandle<()>>,
    startup: Option<Receiver<Result<(), &'static str>>>,
    slot: Option<Slot>,
    filters: Filters,
}

impl Drop for Scripts {
    fn drop(&mut self) {
        // Unsubscribe, destroy views and stop IPC on their owning thread
        // before the process runs C++ static destructors.
        self.slot = None;
        self.control = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Scripts {
    pub(in crate::web) fn configure(
        &mut self,
        policy: engine::shield::Protection,
        sites: &[String],
    ) {
        if self.filters.policy == policy && self.filters.sites == sites {
            return;
        }
        self.filters = Filters {
            policy,
            sites: sites.to_vec(),
        };
        if let Some(tx) = &self.control {
            let _ = tx.send(Control::Policy(self.filters.clone()));
        }
    }
    pub(in crate::web) fn start(&mut self) {
        if self.state != ScriptState::Off {
            return;
        }
        let filters = self.filters.clone();
        let (tx, rx) = mpsc::channel();
        let (ready, status) = mpsc::channel();
        match std::thread::Builder::new()
            .name("ladybird".into())
            .stack_size(4 << 20)
            .spawn(move || run(rx, ready, filters))
        {
            Ok(thread) => {
                self.thread = Some(thread);
                self.control = Some(tx);
                self.startup = Some(status);
                self.state = ScriptState::Starting;
            }
            Err(_) => self.state = ScriptState::Failed(FAILED),
        }
    }
    pub(in crate::web) fn active(&self) -> bool {
        self.state == ScriptState::Ready && self.slot.as_ref().is_some_and(|s| s.visible)
    }
    pub(in crate::web) fn has_view(&self) -> bool {
        self.slot.is_some()
    }
    pub(in crate::web) fn owns(&self, id: Id) -> bool {
        self.slot.as_ref().is_some_and(|s| s.id == id)
    }
    pub(in crate::web) fn open(&mut self, id: Id, h: i32) -> bool {
        if self.slot.is_some() {
            return self.owns(id);
        }
        if let ScriptState::Failed(_) = self.state {
            return false;
        }
        self.slot = Some(Slot {
            id,
            h,
            visible: true,
            focused: false,
            pending: None,
            frame: Default::default(),
            input: None,
            events: None,
            error: None,
        });
        self.connect();
        true
    }
    fn connect(&mut self) {
        let Some(s) = &mut self.slot else { return };
        if self.state != ScriptState::Ready || s.input.is_some() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(64);
        let (reply, events) = mpsc::sync_channel(1);
        if !self.control.as_ref().is_some_and(|c| {
            c.send(Control::Open(s.id, s.h, s.frame.clone(), rx, reply))
                .is_ok()
        }) {
            s.error = Some(FAILED);
            return;
        }
        s.input = Some(tx);
        s.events = Some(events);
        let cmds = [
            Some(Request::Visible(s.visible)),
            Some(Request::Focus(s.focused)),
            s.pending.take(),
        ];
        for r in cmds.into_iter().flatten() {
            self.send(r);
        }
    }
    pub(in crate::web) fn send(&mut self, r: Request) {
        let Some(s) = &mut self.slot else { return };
        if let Request::Visible(on) = &r {
            s.visible = *on;
        }
        if let Some(tx) = &s.input {
            if let Err(e) = tx.try_send(r) {
                match e {
                    mpsc::TrySendError::Full(Request::Scroll(..) | Request::Zoom(..)) => (),
                    _ => s.error = Some("Ladybird is busy. Reload this page"),
                }
            }
            return;
        }
        // Cold start can outlast a navigation. Never replay an obsolete URL
        // or an input event intended for the loading screen.
        match r {
            Request::Load(..) => s.pending = Some(r),
            Request::Traverse(_, url, y) => s.pending = Some(Request::Load(url, y)),
            Request::Stop => s.pending = None,
            Request::Visible(v) => s.visible = v,
            Request::Focus(v) => s.focused = v,
            Request::Resize(h) => s.h = h,
            _ => (),
        }
    }
    pub(in crate::web) fn remove(&mut self, id: Id, pause: bool) {
        if self.owns(id) {
            self.slot = None;
        }
        if self.state != ScriptState::Ready {
            return;
        }
        if let Some(tx) = &self.control {
            let _ = tx.send(Control::Remove(id, pause));
        }
    }
    pub(in crate::web) fn trim(&self) {
        // A focus loss can race startup. Queue the trim so the preloaded
        // blank view is released even while the UI thread is asleep.
        if let Some(tx) = &self.control {
            let _ = tx.send(Control::Trim);
        }
    }
    pub(in crate::web) fn pump(&mut self, out: &mut Vec<(Id, Message)>) {
        if let Some(rx) = &self.startup {
            let ready = match rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err(FAILED),
            };
            self.startup = None;
            self.state = match ready {
                Ok(()) => ScriptState::Ready,
                Err(reason) => {
                    if let Some(s) = &mut self.slot {
                        s.error = Some(reason);
                    }
                    ScriptState::Failed(reason)
                }
            };
            self.connect();
        }
        let Some(s) = &mut self.slot else { return };
        if let Some(rx) = &s.events {
            match rx.try_recv() {
                Ok(mut batch) => out.append(&mut batch),
                Err(TryRecvError::Empty) => (),
                Err(TryRecvError::Disconnected) => {
                    s.events = None;
                    s.error = Some(FAILED);
                }
            }
        }
        if let Some(reason) = s.error.take() {
            out.push((s.id, Message::Error(reason)));
        }
    }
    pub(in crate::web) fn paint(&self, c: &mut Canvas, r: Rect) -> bool {
        self.slot
            .as_ref()
            .is_some_and(|s| s.frame.lock().unwrap().paint(c, r))
    }
}

struct Active {
    id: Id,
    frame: Surface,
    input: Receiver<Request>,
    events: SyncSender<Vec<(Id, Message)>>,
}

fn run(rx: Receiver<Control>, ready: Sender<Result<(), &'static str>>, mut filters: Filters) {
    let mut web = Ladybird::default();
    let height = crate::browser::PAGE_H;
    // A blank, hidden view brings up the renderer and its helpers without
    // a speculative request, history entry or site-specific script.
    if !web.initialize() || !filters.apply(None) || !web.create(0, height) {
        let _ = ready.send(Err(web.startup_error()));
        return;
    }
    web.send(0, Request::Visible(false));
    if ready.send(Ok(())).is_err() {
        return;
    }
    let mut active: Option<Active> = None;
    let mut batch = Vec::new();
    loop {
        let visible = active
            .as_ref()
            .and_then(|v| web.views.get(&v.id))
            .is_some_and(|v| !v.sink.borrow().suspended);
        let delay = if visible { 16 } else { 150 };
        match rx.recv_timeout(Duration::from_millis(delay)) {
            Ok(Control::Open(id, h, frame, input, events)) => {
                batch.clear();
                if let Some(blank) = web.views.remove(&0) {
                    web.views.insert(id, blank);
                    if h != height {
                        web.send(id, Request::Resize(h));
                    }
                } else if !web.create(id, h) {
                    batch.push((id, Message::Error(web.startup_error())));
                }
                active = Some(Active {
                    id,
                    frame,
                    input,
                    events,
                });
            }
            Ok(Control::Remove(id, pause)) => {
                if active.as_ref().is_some_and(|v| v.id == id) {
                    active = None;
                    batch.clear();
                }
                if pause {
                    web.pause(id)
                } else {
                    web.close(id)
                }
                continue;
            }
            Ok(Control::Policy(next)) => {
                if !next.apply(Some(&filters)) {
                    return;
                }
                filters = next;
                continue;
            }
            Ok(Control::Trim) => {
                if active.is_none() {
                    web.close(0);
                }
                web.trim();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
        let Some(v) = &active else {
            web.pump(&mut batch);
            batch.clear();
            continue;
        };
        for cmd in v.input.try_iter().take(64) {
            web.send(v.id, cmd);
        }
        // A single outstanding batch bounds work when the app loses focus.
        let fresh = batch.is_empty();
        if fresh {
            web.pump(&mut batch);
            if batch.iter().any(|(_, m)| matches!(m, Message::Damage))
                && let Some(view) = web.views.get(&v.id)
            {
                let mut sink = view.sink.borrow_mut();
                let mut surface = v.frame.lock().unwrap();
                surface.resize(sink.frame.height as i32);
                if sink.waiting_for_content {
                    surface.clear();
                } else {
                    std::mem::swap(&mut sink.frame.pixels, &mut surface.pixels);
                }
            }
        }
        if fresh {
            for (_, message) in &mut batch {
                if let Message::Article(url, source) = message {
                    *source = source.take().and_then(|html| {
                        super::super::portable::extract_script_article(
                            url,
                            &html,
                            filters.policy,
                            &filters.sites,
                        )
                    });
                }
            }
        }
        if !batch.is_empty()
            && let Err(mpsc::TrySendError::Full(waiting)) =
                v.events.try_send(std::mem::take(&mut batch))
        {
            batch = waiting;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cold() -> (Scripts, Receiver<Control>, Sender<Result<(), &'static str>>) {
        let (control, commands) = mpsc::channel();
        let (ready, status) = mpsc::channel();
        let mut scripts = Scripts::default();
        scripts.state = ScriptState::Starting;
        scripts.control = Some(control);
        scripts.startup = Some(status);
        (scripts, commands, ready)
    }

    #[test]
    fn only_latest_navigation_and_window_state_survive_preload() {
        let (mut js, commands, ready) = cold();
        assert!(js.open(7, 1210));
        assert!(!js.open(8, 1210));
        js.send(Request::Load("https://old.test/".into(), 0));
        js.send(Request::Text("private".into()));
        js.send(Request::Resize(1000));
        js.send(Request::Visible(false));
        let next = Request::Load("https://new.test/".into(), 80);
        js.send(next.clone());
        assert!(commands.try_recv().is_err());
        ready.send(Ok(())).unwrap();
        js.pump(&mut vec![]);
        let Control::Open(7, 1000, _, input, _) = commands.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(
            input.try_iter().collect::<Vec<_>>(),
            [Request::Visible(false), Request::Focus(false), next]
        );
    }

    #[test]
    fn trim_during_startup_reaches_the_hidden_preload() {
        let (mut js, commands, ready) = cold();
        js.trim();
        assert!(matches!(commands.try_recv(), Ok(Control::Trim)));
        ready.send(Ok(())).unwrap();
        js.pump(&mut vec![]);
        assert!(!js.has_view());
        assert!(commands.try_recv().is_err());
    }

    #[test]
    fn stopped_and_closed_tabs_never_visit_the_queued_url() {
        for close in [false, true] {
            let (mut js, commands, ready) = cold();
            js.open(9, 1234);
            js.send(Request::Load("https://old.test/".into(), 0));
            if close {
                js.remove(9, false);
            } else {
                js.send(Request::Stop);
            }
            ready.send(Ok(())).unwrap();
            js.pump(&mut vec![]);
            if close {
                assert!(commands.try_recv().is_err());
            } else {
                let Control::Open(_, _, _, input, _) = commands.try_recv().unwrap() else {
                    panic!()
                };
                assert!(!input.try_iter().any(|r| matches!(r, Request::Load(..))));
            }
        }
    }

    #[test]
    fn old_callbacks_cannot_reach_a_restored_tab() {
        let (mut js, commands, ready) = cold();
        ready.send(Ok(())).unwrap();
        js.pump(&mut vec![]);
        js.open(2, 1234);
        let Control::Open(_, _, _, _input, reply) = commands.try_recv().unwrap() else {
            panic!()
        };
        js.remove(2, true);
        js.open(2, 1234);
        assert!(reply.try_send(vec![(2, Message::Ready)]).is_err());
        let mut messages = vec![];
        js.pump(&mut messages);
        assert!(messages.is_empty());
    }

    #[test]
    fn failure_is_reported_once_without_retrying_on_every_paint() {
        let (mut js, _, ready) = cold();
        js.open(3, 1234);
        ready.send(Err("missing library")).unwrap();
        let mut messages = vec![];
        js.pump(&mut messages);
        js.start();
        js.pump(&mut messages);
        assert_eq!(js.state, ScriptState::Failed("missing library"));
        assert!(matches!(
            messages.as_slice(),
            [(3, Message::Error("missing library"))]
        ));
    }
}
