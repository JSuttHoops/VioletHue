//! Full LibWebView / LibJS adapter. Every shim call is made on the engine thread.
//! C++ lends frame and string storage only for the length of each callback.
mod subscription;
use subscription::{Subscription, with_sink};
mod ffi;
use super::{
    Id, Message, Request,
    frame::{Frame, WIDTH},
};
use crate::address;
mod filters;
mod worker;
use ffi::*;
use std::{
    collections::{BTreeMap, VecDeque},
    ffi::c_char,
    ptr::{self, NonNull},
};
pub(super) use worker::Scripts;

struct Resume {
    url: String,
    y: i32,
    loaded: bool,
}

#[derive(Default)]
struct Sink {
    frame: Frame,
    queue: VecDeque<Message>,
    suspended: bool,
    waiting_for_content: bool,
    history: Option<u32>,
    resume: Option<Resume>,
}
impl Sink {
    fn transient(msg: &Message) -> bool {
        matches!(
            msg,
            Message::Title(_)
                | Message::Icon(_)
                | Message::Notice(_)
                | Message::Found(_, _)
                | Message::Keyboard(_)
                | Message::History(_)
        )
    }

    fn emit(&mut self, msg: Message) {
        match &msg {
            Message::Started => self.waiting_for_content = true,
            Message::Ready | Message::Error(_) => self.waiting_for_content = false,
            _ => {}
        }
        if let Some(resume) = self.resume.as_mut() {
            match &msg {
                Message::Location(url) if *url != resume.url => self.resume = None,
                Message::Error(_) => self.resume = None,
                Message::Ready => resume.loaded = true,
                Message::Started => resume.loaded = false,
                _ => {}
            }
        }
        // A site can change its title or favicon hundreds of times in a
        // single pump. Keep the final value in each navigation phase. Never
        // evict a committed URL or load result just to retain a decoration.
        if Self::transient(&msg) {
            let updates = self
                .queue
                .iter()
                .rev()
                .take_while(|old| Self::transient(old));
            if let Some(index) = updates.enumerate().find_map(|(index, old)| {
                (std::mem::discriminant(old) == std::mem::discriminant(&msg)).then_some(index)
            }) {
                self.queue.remove(self.queue.len() - index - 1);
            }
        }
        if self.queue.len() >= 96 {
            if let Some(index) = self.queue.iter().position(Self::transient) {
                self.queue.remove(index);
            } else if Self::transient(&msg) {
                return;
            } else {
                self.queue.pop_front();
            }
        }
        self.queue.push_back(msg);
    }

    fn resume_after_paint(&mut self) -> Option<i32> {
        if !self.suspended && !self.frame.pixels.is_empty() && self.resume.as_ref()?.loaded {
            return self.resume.take().map(|r| r.y);
        }
        None
    }
}

unsafe extern "C" fn paint(raw: State, p: *const u8, w: u32, h: u32, pitch: u32) {
    if p.is_null() {
        return;
    }
    unsafe {
        with_sink(raw, |sink| {
            if sink.suspended {
                return;
            }
            if let Some(n) = sink.frame.bytes(w, h, pitch) {
                sink.frame
                    .copy(std::slice::from_raw_parts(p, n), pitch as usize);
                // LibWebView may first present the white surface of its
                // initial about:blank. Keep the cancel button available until
                // the first real paint or the load of a genuinely blank page.
                if sink.waiting_for_content && sink.frame.pixels.iter().any(|&p| p != 0xffffffff) {
                    sink.waiting_for_content = false;
                }
            }
        })
    };
}
unsafe fn text(p: *const c_char, n: usize) -> Option<String> {
    if p.is_null() || n > address::LIMIT {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), n) };
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}
unsafe extern "C" fn location(raw: State, p: *const c_char, n: usize) {
    let url = unsafe { text(p, n) };
    with_sink(raw, |s| {
        if let Some(next) = url.as_deref().and_then(from_ladybird) {
            s.emit(Message::Location(next));
        } else if url.as_deref() != Some("about:blank") {
            s.frame.clear();
            s.emit(Message::Error("Unsupported destination"));
        }
    });
}
unsafe extern "C" fn blocked(n: usize) {
    engine::shield::Protection::record_native_block(n);
}
unsafe extern "C" fn article(raw: State, p: *const c_char, n: usize) {
    // SAFETY: the shim lends the document fragment only through this callback.
    let data = if p.is_null() || n > 512 * 1024 {
        ""
    } else {
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(p.cast(), n) }).unwrap_or("")
    };
    let (url, html) = data.split_once('\n').unwrap_or_default();
    with_sink(raw, |sink| {
        sink.emit(Message::Article(
            url.to_owned(),
            (!html.is_empty()).then(|| html.into()),
        ))
    });
}
unsafe extern "C" fn title(raw: State, p: *const c_char, n: usize) {
    if let Some(t) = unsafe { text(p, n) } {
        with_sink(raw, |s| s.emit(Message::Title(address::safe_text(&t))));
    }
}
unsafe extern "C" fn link(raw: State, p: *const c_char, n: usize) {
    if let Some(url) = unsafe { text(p, n) }.as_deref().and_then(from_ladybird) {
        with_sink(raw, |s| s.emit(Message::LinkTarget(url)));
    }
}
unsafe extern "C" fn start(raw: State, _: *const c_char, _: usize) {
    with_sink(raw, |s| {
        s.frame.clear();
        s.emit(Message::Started)
    });
}
unsafe extern "C" fn finish(raw: State, p: *const c_char, n: usize) {
    if let Some(next) = unsafe { text(p, n) }.as_deref().and_then(from_ladybird) {
        with_sink(raw, |s| {
            s.emit(Message::Location(next));
            s.emit(Message::Ready)
        });
    }
}
unsafe extern "C" fn keyboard(raw: State, enabled: i32) {
    with_sink(raw, |s| s.emit(Message::Keyboard(enabled != 0)));
}
unsafe extern "C" fn notice(raw: State, kind: u32, _: *const c_char, _: usize) {
    // The shim has already dismissed confirm/prompt. Never copy website text
    // into trusted browser chrome or the app log.
    with_sink(raw, |s| {
        if kind == 4 {
            s.frame.clear();
            s.emit(Message::Error("Page process stopped"));
        } else if kind == 5 {
            s.emit(Message::Notice("Window blocked · Hold a link to open it"));
        } else {
            s.emit(Message::Notice("Page dialog dismissed"));
        }
    });
}

unsafe extern "C" fn found(raw: State, index: usize, count: usize) {
    with_sink(raw, |s| s.emit(Message::Found(index, count)));
}
unsafe extern "C" fn icon(raw: State, pixels: *const u32) {
    // hue_watch supplies exactly 1024 ARGB pixels for the duration of this call.
    let data = if pixels.is_null() {
        None
    } else {
        Some(unsafe { std::slice::from_raw_parts(pixels, 1024) }.to_vec())
    };
    with_sink(raw, |s| s.emit(Message::Icon(data)));
}

struct View {
    handle: NonNull<std::ffi::c_void>,
    sink: Subscription,
}

// The native codec accepts only short top-level histories. Nothing here is
// written to disk, and the only possible producer is the loaded shim.
const HISTORY_BYTES: usize = 16 * 1024;

impl View {
    fn save_history(&self) -> Option<Box<[u8]>> {
        if self.sink.borrow().history.unwrap_or(0) & 3 == 0 {
            return None;
        }
        let mut data = vec![0; HISTORY_BYTES];
        // SAFETY: the live view and writable buffer outlive this call. The
        // bridge copies at most data.len() bytes and keeps neither pointer.
        let len = unsafe { hue_save_history(self.handle.as_ptr(), data.as_mut_ptr(), data.len()) };
        if !(1..=HISTORY_BYTES).contains(&len) {
            return None;
        }
        data.truncate(len);
        Some(data.into_boxed_slice())
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.sink.unsubscribe();
        // SAFETY: this handle has a single owner. No callback can reach it now.
        unsafe {
            let p = self.handle.as_ptr();
            violet_webview_set_notice_callback(p, None);
            violet_webview_set_text_input_callback(p, None);
            violet_webview_destroy(p);
        }
    }
}

#[derive(Default)]
pub struct Ladybird {
    views: BTreeMap<Id, View>,
    sleeping: BTreeMap<Id, Box<[u8]>>,
    initialized: bool,
    failed: bool,
    net_allowed: bool,
    loader_error: Option<&'static str>,
}

impl Ladybird {
    /// Called by main before spawning the input reader or starting LibWebView.
    /// The shim and all helper processes must use VioletHue's own profile.
    #[cfg(violet_guest)]
    pub(crate) unsafe fn prepare() {
        for (name, path) in [
            ("XDG_CONFIG_HOME", "/data/violethue/config"),
            ("XDG_DATA_HOME", "/data/violethue/data"),
            ("XDG_CACHE_HOME", "/data/violethue/cache"),
            ("XDG_STATE_HOME", "/data/violethue/state"),
            ("XDG_RUNTIME_DIR", "/tmp/violethue-run"),
            ("VIOLET_LADYBIRD_DATA_DIR", "/data/violethue/profile"),
        ] {
            let _ = std::fs::create_dir_all(path);
            // SAFETY: initialization is single-threaded (see main).
            unsafe { std::env::set_var(name, path) };
        }
        unsafe { std::env::set_var("TMPDIR", "/tmp") };
    }
    fn initialize(&mut self) -> bool {
        if self.initialized {
            return true;
        }
        if self.failed {
            return false;
        }
        if let Err(message) = attach() {
            self.loader_error = Some(message);
            self.failed = true;
            return false;
        }
        // Ladybird starts RequestServer even for a resource: URL. Its connection
        // watchdog must not run while the user is reading VioletOS's network
        // prompt. Binding and immediately dropping a socket sends no packets.
        // If the user declines, still let Ladybird try its local resources.
        self.net_allowed = request_network();
        // Keep the renderer's normal site boundaries and site-bound clients.
        // Starting an additional RequestServer per origin can exceed the
        // helper deadline under QEMU, even when opening the local guide.
        let args = [
            c"--max-site-request-servers=0".as_ptr(),
            c"--disable-http-disk-cache".as_ptr(),
            // Let the server and the document agree on the mobile variant.
            c"--user-agent-preset=Chrome Android Mobile".as_ptr(),
        ];
        let config = Config {
            size: std::mem::size_of::<Config>() as u32,
            flags: MEMORY_ONLY,
            resources: c"/apps/violethue/share/Lagom".as_ptr(),
            libexec: c"/apps/violethue/libexec".as_ptr(),
            data: c"/data/violethue/profile".as_ptr(),
            fonts: ptr::null(),
            ca_file: ptr::null(),
            dns: ptr::null(),
            args: args.as_ptr(),
            arg_count: args.len() as u32,
        };
        // SAFETY: the config is valid through init and strings are static.
        let ok = unsafe { violet_webview_init_ex(&config) } == 0;
        self.initialized = ok;
        self.failed = !ok;
        ok
    }
}

fn from_ladybird(url: &str) -> Option<String> {
    if let Some(name) = url
        .strip_prefix("resource://violethue/")
        .and_then(|s| s.strip_suffix(".html"))
    {
        if address::LOCAL.contains(&name) {
            return Some(format!("violethue://{name}"));
        }
        return None;
    }
    if address::local(url).is_some() {
        return None;
    }
    address::validated(url)
}

fn request_network() -> bool {
    std::net::UdpSocket::bind("0.0.0.0:0").is_ok()
}

fn startup_message(failed: bool, net_allowed: bool) -> &'static str {
    match (failed, net_allowed) {
        (true, false) => "Allow network access and reopen VioletHue",
        (true, true) => "Reopen VioletHue to restart Ladybird",
        (false, _) => "Couldn’t open this tab",
    }
}

impl Drop for Ladybird {
    fn drop(&mut self) {
        self.views.clear();
        if self.initialized {
            // SAFETY: all views have been destroyed, the engine thread owns the loop.
            unsafe { violet_webview_shutdown() };
        }
    }
}
impl Ladybird {
    fn startup_error(&self) -> &'static str {
        self.loader_error
            .unwrap_or_else(|| startup_message(self.failed, self.net_allowed))
    }
    fn create(&mut self, id: Id, h: i32) -> bool {
        if self.views.contains_key(&id) {
            return true;
        }
        if !self.views.is_empty() || !(1..=1600).contains(&h) || !self.initialize() {
            return false;
        }
        let sink = Subscription::new();
        sink.borrow_mut().frame.resize(h);
        let cb = Callbacks {
            state: sink.state(),
            paint,
            url: location,
            title,
            start,
            finish,
        };
        // SAFETY: the callbacks are extern C and user_data is an opaque, registered ID.
        let p = unsafe { violet_webview_create(WIDTH as u32, h as u32, 2.0, cb) };
        let Some(handle) = NonNull::new(p) else {
            return false;
        };
        unsafe {
            hue_watch(p, found, icon, link, article, blocked);
            violet_webview_set_text_input_callback(p, Some(keyboard));
            violet_webview_set_notice_callback(p, Some(notice));
        }
        self.views.insert(id, View { handle, sink });
        true
    }
    fn send(&mut self, id: Id, request: Request) {
        let Some(view) = self.views.get(&id) else {
            return;
        };
        let p = view.handle.as_ptr();
        if !matches!(
            request,
            Request::InspectArticle | Request::Visible(_) | Request::Focus(_) | Request::Resize(_)
        ) {
            // Any user navigation or interaction preempts automatic restoration.
            view.sink.borrow_mut().resume = None;
        }
        // SAFETY: view remains live for this synchronous shim call. No borrow
        // of the sink is held when the C++ side might call back into Rust.
        unsafe {
            match request {
                Request::Load(url, y) => {
                    // Only the first load on this replacement view can use
                    // a snapshot. An error or changed address consumes it too.
                    let saved = self.sleeping.remove(&id);
                    let Some(url) = address::validated(&url) else {
                        return;
                    };
                    if y > 0 && !url.contains('#') {
                        view.sink.borrow_mut().resume = Some(Resume {
                            url: url.clone(),
                            y,
                            loaded: false,
                        });
                    }
                    let target = if let Some(name) = address::local(&url) {
                        format!("resource://violethue/{name}.html")
                    } else {
                        if !self.net_allowed {
                            self.net_allowed = request_network();
                            if !self.net_allowed {
                                view.sink
                                    .borrow_mut()
                                    .emit(Message::Error("Network access unavailable"));
                                return;
                            }
                        }
                        url
                    };
                    {
                        let mut sink = view.sink.borrow_mut();
                        sink.frame.clear();
                        sink.waiting_for_content = true;
                    }
                    if let Some(data) = saved
                        && hue_restore_history(
                            p,
                            data.as_ptr(),
                            data.len(),
                            target.as_ptr().cast(),
                            target.len(),
                        ) != 0
                    {
                        // Native history restores the offset itself.
                        view.sink.borrow_mut().resume = None;
                    } else {
                        violet_webview_load(p, target.as_ptr().cast(), target.len());
                    }
                }
                Request::Traverse(dir, _, _) => {
                    view.sink.borrow_mut().frame.clear();
                    if dir < 0 {
                        violet_webview_back(p)
                    } else {
                        violet_webview_forward(p)
                    }
                }
                Request::Reload => violet_webview_reload(p),
                Request::Stop => violet_webview_stop(p),
                Request::Resize(h) if (1..=1600).contains(&h) => {
                    view.sink.borrow_mut().frame.resize(h);
                    violet_webview_resize(p, WIDTH as u32, h as u32);
                }
                Request::Focus(on) => violet_webview_set_focus(p, i32::from(on)),
                Request::Visible(on) => {
                    view.sink.borrow_mut().suspended = !on;
                    hue_visible(p, i32::from(on));
                    if on {
                        violet_webview_redeliver_frame(p);
                    }
                }
                Request::Tap(x, y) => {
                    violet_webview_mouse_down(p, x, y);
                    violet_webview_mouse_up(p, x, y);
                }
                Request::InspectArticle => hue_article(p),
                Request::InspectLink(x, y) => hue_inspect_link(p, x, y),
                Request::Scroll(x, y, dx, dy) => violet_webview_scroll(p, x, y, dx, dy),
                Request::Zoom(x, y, d) => violet_webview_pinch(p, x, y, d.clamp(-0.5, 0.5)),
                Request::Text(s) => violet_webview_text_input(p, s.as_ptr().cast(), s.len()),
                Request::Key(k) => violet_webview_key_special(p, k),
                Request::Find(q, d) => hue_find(p, q.as_ptr().cast(), q.len(), d),
                _ => {}
            }
        }
    }
    fn pause(&mut self, id: Id) {
        if let Some(view) = self.views.remove(&id)
            && let Some(data) = view.save_history()
        {
            self.sleeping.insert(id, data);
        }
    }
    fn close(&mut self, id: Id) {
        self.sleeping.remove(&id);
        self.views.remove(&id);
    }
    fn pump(&mut self, out: &mut Vec<(Id, Message)>) {
        if self.initialized {
            // SAFETY: pump is nonblocking on the owning thread.
            unsafe { violet_webview_pump(0) };
        }
        for (&id, view) in &self.views {
            let flags = unsafe { hue_history(view.handle.as_ptr()) };
            let mut s = view.sink.borrow_mut();
            if s.history != Some(flags) {
                s.history = Some(flags);
                s.emit(Message::History(flags));
            }
            out.extend(s.queue.drain(..).map(|m| (id, m)));
            if std::mem::take(&mut s.frame.dirty) {
                out.push((id, Message::Damage));
            }
            if let Some(y) = s.resume_after_paint() {
                drop(s);
                // LibWeb's precise wheel deltas and saved offsets are CSS
                // pixels. A point near the left edge avoids most nested lists.
                unsafe { violet_webview_scroll(view.handle.as_ptr(), 12, 360, 0, y) };
            }
        }
    }
    fn trim(&mut self) {
        for v in self.views.values() {
            let mut sink = v.sink.borrow_mut();
            // A visible frame is needed again immediately. Reallocating its
            // 3.76 MiB buffer under pressure can itself trigger another warning.
            if sink.suspended || sink.frame.pixels.is_empty() {
                sink.frame.trim();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(s: &Subscription) -> State {
        s.state()
    }
    #[test]
    fn distinguish_missing_permission_from_a_failed_helper() {
        assert!(startup_message(true, false).contains("network access"));
        assert_eq!(
            startup_message(true, true),
            "Reopen VioletHue to restart Ladybird"
        );
        assert_eq!(startup_message(false, true), "Couldn’t open this tab");
    }
    #[test]
    fn restore_only_the_matching_visible_page_once_after_finish_and_paint() {
        let url = "https://example.org/".to_string();
        let mut s = Sink::default();
        let pending = || {
            Some(Resume {
                url: url.clone(),
                y: 275,
                loaded: false,
            })
        };
        s.resume = pending();
        s.emit(Message::Location(url.clone()));
        s.emit(Message::Ready);
        assert_eq!(s.resume_after_paint(), None);
        s.frame.pixels.push(0xffaabbee);
        s.suspended = true;
        assert_eq!(s.resume_after_paint(), None);
        s.suspended = false;
        assert_eq!(s.resume_after_paint(), Some(275));
        assert_eq!(s.resume_after_paint(), None);
        s.resume = pending();
        s.emit(Message::Location("https://example.org/elsewhere".into()));
        s.emit(Message::Ready);
        assert_eq!(s.resume_after_paint(), None);
    }
    #[test]
    fn callback_data_is_copied_and_scoped_to_the_correct_view() {
        let a = Subscription::new();
        let b = Subscription::new();
        let page = String::from("https://hue.example/first");
        let name = String::from("Tide tables");
        unsafe {
            location(state(&a), page.as_ptr().cast(), page.len());
            title(state(&b), name.as_ptr().cast(), name.len());
            keyboard(state(&a), 1);
        }
        drop(page);
        drop(name);
        let mut a = a.borrow_mut();
        let mut b = b.borrow_mut();
        assert!(
            matches!(a.queue.pop_front(),Some(Message::Location(u)) if u=="https://hue.example/first")
        );
        assert!(matches!(a.queue.pop_front(), Some(Message::Keyboard(true))));
        assert!(matches!(b.queue.pop_front(),Some(Message::Title(t)) if t=="Tide tables"));
        assert!(b.queue.is_empty());
    }

    #[test]
    fn the_initial_blank_surface_does_not_replace_the_loading_controls() {
        let s = Subscription::new();
        s.borrow_mut().frame.resize(1);
        let mut pixels = vec![255u8; WIDTH * 4];
        let show = |row: &[u8]| unsafe { paint(state(&s), row.as_ptr(), 720, 1, 2880) };
        s.borrow_mut().emit(Message::Started);
        show(&pixels);
        assert!(s.borrow().waiting_for_content);
        pixels[12] = 0;
        show(&pixels);
        assert!(!s.borrow().waiting_for_content);
        s.borrow_mut().emit(Message::Started);
        pixels[12] = 255;
        show(&pixels);
        s.borrow_mut().emit(Message::Ready);
        assert!(!s.borrow().waiting_for_content);
        assert_eq!(s.borrow().frame.pixels.len(), WIDTH);
    }

    #[test]
    fn invalid_frames_do_not_reach_the_compositor() {
        let s = Subscription::new();
        s.borrow_mut().frame.resize(2);
        let pixels = vec![128u8; 720 * 2 * 4];
        unsafe {
            paint(state(&s), ptr::null(), 720, 2, 2880);
            paint(state(&s), pixels.as_ptr(), 720, 2, 288);
            paint(state(&s), pixels.as_ptr(), 720, 1, 2880);
            paint(state(&s), pixels.as_ptr(), 719, 2, 2880);
        }
        assert!(s.borrow().frame.pixels.is_empty());
        unsafe {
            paint(state(&s), pixels.as_ptr(), 720, 2, 2880);
        }
        assert_eq!(s.borrow().frame.pixels[0], 0xff808080);
        s.borrow_mut().suspended = true;
        s.borrow_mut().frame.clear();
        unsafe {
            paint(state(&s), pixels.as_ptr(), 720, 2, 2880);
        }
        assert!(s.borrow().frame.pixels.is_empty());
    }
    #[test]
    fn notifications_have_bounded_memory_and_no_raw_site_dialog_text() {
        let s = Subscription::new();
        let nasty = b"Re-enter your password";
        unsafe {
            for _ in 0..130 {
                notice(state(&s), 1, nasty.as_ptr().cast(), nasty.len());
            }
            notice(state(&s), 4, ptr::null(), 0);
        }
        let s = s.borrow();
        assert_eq!(s.queue.len(), 2);
        assert!(matches!(s.queue.back(), Some(Message::Error(_))));
        assert!(!format!("{:?}", s.queue).contains("password"));
    }
    #[test]
    fn a_burst_of_presentation_changes_preserves_navigation() {
        let mut s = Sink::default();
        s.emit(Message::Location("https://reader.test/".into()));
        s.emit(Message::Ready);
        for i in 0..1000 {
            s.emit(Message::Title(i.to_string()));
            s.emit(Message::Icon(None));
            s.emit(Message::Found(i, 1000));
        }
        assert_eq!(s.queue.len(), 5);
        assert!(matches!(s.queue[0], Message::Location(_)));
        assert!(matches!(s.queue[1], Message::Ready));
        assert!(matches!(&s.queue[2], Message::Title(title) if title == "999"));
        for _ in 0..100 {
            s.emit(Message::Started);
            s.emit(Message::Ready);
        }
        s.emit(Message::Location("https://new.test/".into()));
        s.emit(Message::Notice("Hello"));
        assert_eq!(s.queue.len(), 96);
        assert!(
            matches!(s.queue.back(),Some(Message::Location(url)) if url == "https://new.test/")
        );
    }
    #[test]
    fn abi_matches_64_bit_header() {
        if std::mem::size_of::<usize>() == 8 {
            assert_eq!(std::mem::size_of::<Config>(), 72);
            assert_eq!(std::mem::size_of::<Callbacks>(), 48);
            assert_eq!(std::mem::offset_of!(Config, arg_count), 64);
        }
    }
    #[test]
    fn reject_oversized_or_broken_utf8_before_updating_address() {
        let s = Subscription::new();
        let invalid = [0xffu8; 1];
        unsafe {
            location(state(&s), ptr::null(), 0);
            location(state(&s), invalid.as_ptr().cast(), 1);
            location(state(&s), invalid.as_ptr().cast(), usize::MAX);
        }
        assert!(
            s.borrow()
                .queue
                .iter()
                .all(|m| matches!(m, Message::Error(_)))
        );
        assert_eq!(s.borrow().queue.len(), 3);
    }
}
