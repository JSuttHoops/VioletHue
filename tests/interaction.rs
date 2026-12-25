//! Scripted browser state tests. No network, clock, global clipboard or disk.
use engine::violet::{Canvas, Rect};
use std::collections::HashSet;
use violethue::{
    address::{self, Provider},
    browser::{Action as A, Browser, EDIT_BOTTOM, PAGE_H, Panel, Pref, TOP},
    edit::Key,
    profile::Profile,
    tabs::{Id, Status, TAB_LIMIT, UNDO_MS},
    ui::Renderer,
    web::{Engine, Message, Request},
};

#[derive(Default)]
struct Spy {
    protection: Option<engine::shield::Protection>,
    live: HashSet<Id>,
    sent: Vec<(Id, Request)>,
    queue: Vec<(Id, Message)>,
    trims: usize,
    fail_create: bool,
    pending_first_paint: bool,
}
impl Engine for Spy {
    const NAME: &'static str = "Test";
    const CAN_FIND: bool = true;
    const CAN_ZOOM: bool = true;
    const OPAQUE_FRAME: bool = true;
    fn set_protection(&mut self, policy: engine::shield::Protection) {
        self.protection = Some(policy);
    }
    fn create(&mut self, id: Id, _: i32) -> bool {
        assert!(
            self.live.is_empty(),
            "previous page must close before allocation"
        );
        !self.fail_create && self.live.insert(id)
    }
    fn close(&mut self, id: Id) {
        self.live.remove(&id);
    }
    fn send(&mut self, id: Id, r: Request) {
        assert!(self.live.contains(&id), "sent to missing view");
        self.sent.push((id, r));
    }
    fn pump(&mut self, out: &mut Vec<(Id, Message)>) {
        out.append(&mut self.queue);
    }
    fn paint(&self, id: Id, c: &mut Canvas, r: Rect) -> bool {
        if self.pending_first_paint || !self.live.contains(&id) {
            return false;
        }
        c.fill(
            r,
            if id.is_multiple_of(2) {
                0xff112233
            } else {
                0xff445566
            },
        );
        true
    }
    fn trim(&mut self) {
        self.trims += 1;
    }
    fn has_work(&self) -> bool {
        false
    }
}
type App = Browser<Spy>;

fn blank() -> App {
    App::new(Spy::default(), Profile::default())
}

#[test]
fn previous_views_sleep_immediately_but_the_active_page_and_its_metadata_survive() {
    let mut a = blank();
    let first = open(&mut a, "one.test");
    a.receive(first, Message::Title("One".into()));
    a.receive(first, Message::Icon(Some(vec![0xff445566; 1024])));
    a.receive(first, Message::Scroll(172));
    let second = open(&mut a, "two.test");
    let mut ui = Renderer::default();
    let mut c = Canvas::new(720, 1600);
    ui.draw(&mut a, &mut c);
    assert_eq!(a.engine.live, HashSet::from([second]));
    let t = a.tabs.by_id(first).unwrap();
    assert_eq!(t.status, Status::Paused);
    assert!(t.icon.is_none());
    assert_eq!(t.label(), "One");
    a.receive(first, Message::Title("Late".into()));
    assert_eq!(a.tabs.by_id(first).unwrap().label(), "One");
    a.act(A::Deck);
    a.center(0);
    a.update(60_000);
    ui.draw(&mut a, &mut c);
    assert_ne!(c.get(218, 522), 0xff445566, "expired thumbnail");
    assert_eq!(loads(&a), 2, "previewing a tab must never trigger a reload");
    assert_eq!(a.engine.live, HashSet::from([second]));
    a.act(A::Pick(first));
    assert!(
        a.engine
            .sent
            .contains(&(first, Request::Load("https://one.test/".into(), 172)))
    );
    a.update(90_000);
    assert_eq!(a.engine.live, HashSet::from([first]));
}

#[test]
fn memory_pressure_and_idle_time_preserve_typed_input_after_blur() {
    let mut a = blank();
    let id = open(&mut a, "draft.test");
    a.receive(id, Message::Keyboard(true));
    a.key(Key::Char('a'));
    a.receive(id, Message::Keyboard(false));
    a.update(30_000 + 100);
    a.low_memory();
    a.focus_changed(false);
    a.focus_changed(true);
    assert!(a.engine.live.contains(&id));
    a.act(A::New);
    enter(&mut a, "three.test");
    assert_eq!(a.panel, Panel::Pause);
    a.act(A::Dismiss);
    assert!(a.engine.live.contains(&id));
}

#[test]
fn sleeping_a_stopped_or_failed_page_requires_an_explicit_retry() {
    for state in [Status::Stopped, Status::Failed("Offline")] {
        let mut a = blank();
        enter(&mut a, "old.test");
        let id = a.tabs.active().unwrap();
        if state == Status::Stopped {
            a.act(A::Reload);
        } else {
            a.receive(id, Message::Error("Offline"));
        }
        open(&mut a, "next.test");
        a.update(30_000 + 1);
        assert!(!a.engine.live.contains(&id));
        a.act(A::Pick(id));
        assert_eq!(a.tabs.current().unwrap().status, state);
        assert_eq!(loads(&a), 2);
        a.act(A::Reload);
        assert_eq!(loads(&a), 3);
        assert!(a.busy());
    }
}

#[test]
fn an_autofocused_field_alone_does_not_keep_a_tab_alive() {
    let mut a = blank();
    let id = open(&mut a, "first.test");
    a.receive(id, Message::Keyboard(true));
    let selected = open(&mut a, "next.test");
    a.update(30_000);
    assert_eq!(a.engine.live, HashSet::from([selected]));
    assert_eq!(a.tabs.by_id(id).unwrap().status, Status::Paused);
}

#[test]
fn pressure_releases_an_unedited_background_immediately() {
    let mut a = blank();
    let id = open(&mut a, "first.test");
    let active = open(&mut a, "second.test");
    a.low_memory();
    assert_eq!(a.tabs.by_id(id).unwrap().status, Status::Paused);
    assert_eq!(a.engine.live, HashSet::from([active]));
    a.act(A::New);
    enter(&mut a, "third.test");
    assert_eq!(
        a.panel,
        Panel::Page,
        "spare slot no longer needs confirmation"
    );
}

#[test]
fn the_browser_releases_the_old_view_before_creating_the_next_one() {
    let mut a = blank();
    let first = open(&mut a, "first.test");
    a.receive(first, Message::Scroll(615));
    let second = open(&mut a, "second.test");
    assert_eq!(a.engine.live, HashSet::from([second]));
    assert_eq!(a.tabs.by_id(first).unwrap().status, Status::Paused);
    a.act(A::Pick(first));
    assert_eq!(a.engine.live, HashSet::from([first]));
    assert!(
        a.engine
            .sent
            .contains(&(first, Request::Load("https://first.test/".into(), 615)))
    );
    let third = open(&mut a, "third.test");
    assert_eq!(a.engine.live, HashSet::from([third]));
}

#[test]
fn a_full_deck_keeps_one_document_and_all_reading_positions() {
    let mut a = blank();
    let mut ids = Vec::new();
    for i in 0..TAB_LIMIT {
        let url = format!("https://example.test/story-{i}");
        let id = open(&mut a, &url);
        let y = 200 + 37 * i as i32;
        a.receive(id, Message::Scroll(y));
        ids.push((id, url, y));
        assert_eq!(a.engine.live, HashSet::from([id]));
    }
    a.act(A::New);
    enter(&mut a, "overflow.test");
    assert_eq!(a.tabs.all.len(), TAB_LIMIT);
    assert_eq!(loads(&a), TAB_LIMIT);
    a.act(A::Dismiss);
    let mut ui = Renderer::default();
    let mut frame = Canvas::new(720, 1600);
    a.act(A::Deck);
    for i in 0..TAB_LIMIT {
        a.center(i);
        a.update(a.now + 400);
        ui.draw(&mut a, &mut frame);
        assert_eq!(loads(&a), TAB_LIMIT);
    }
    for (i, (id, url, y)) in ids.into_iter().enumerate() {
        a.act(A::Pick(id));
        assert_eq!(a.engine.live, HashSet::from([id]));
        assert_eq!(loads(&a), TAB_LIMIT + i + 1);
        assert!(a.engine.sent.contains(&(id, Request::Load(url, y))));
        a.receive(id, Message::Ready);
        a.low_memory();
        a.update(a.now + 30_000 + 1);
        assert_eq!(a.live_count(), 1);
        assert_eq!(a.tabs.active(), Some(id));
    }
}

#[test]
fn only_consent_can_replace_the_active_draft() {
    let mut a = blank();
    let first = open(&mut a, "draft.test");
    a.receive(first, Message::Keyboard(true));
    a.key(Key::Char('a'));
    a.act(A::New);
    enter(&mut a, "next.test");
    assert_eq!(a.panel, Panel::Pause);
    assert_eq!(a.paused, Some(first));
    assert_eq!(a.engine.live, HashSet::from([first]));
    assert_eq!(loads(&a), 1);
    a.act(A::ConfirmPause);
    assert_eq!(a.tabs.by_id(first).unwrap().status, Status::Paused);
    assert_eq!(a.engine.live.len(), 1);
    assert_eq!(a.tabs.current().unwrap().url(), "https://next.test/");
    assert_eq!(loads(&a), 2);
}

fn enter(a: &mut App, q: &str) {
    for ch in q.chars() {
        a.key(Key::Char(ch));
    }
    a.key(Key::Enter);
}
fn open(a: &mut App, q: &str) -> Id {
    if a.panel != Panel::Search {
        a.act(A::New);
    }
    enter(a, q);
    let id = a.tabs.active().unwrap();
    a.receive(id, Message::Ready);
    id
}
fn loads(a: &App) -> usize {
    a.engine
        .sent
        .iter()
        .filter(|(_, msg)| matches!(msg, Request::Load(..)))
        .count()
}

#[test]
fn lite_is_default_and_existing_profiles_keep_their_choice() {
    for raw in ["", "{}", r#"{"provider":null}"#] {
        assert_eq!(Profile::parse(raw).provider, Some(Provider::DuckDuckGo));
    }
    for old in ["Google", "Mojeek"] {
        let p = Profile::parse(&format!(
            r#"{{"provider":"{old}","reduced_motion":true,"pins":[{{"title":"News","url":"https://news.example/"}}]}}"#
        ));
        assert_eq!(p.provider, Some(Provider::DuckDuckGo));
        assert!(p.reduced_motion && p.pinned("https://news.example/"));
        assert!(!p.encode().contains(old));
    }
    let mut a = blank();
    enter(&mut a, "violet os");
    assert_eq!(
        a.tabs.current().unwrap().url(),
        "https://lite.duckduckgo.com/lite/?q=violet+os"
    );
    assert_eq!(loads(&a), 1);
}

#[test]
fn engine_picker_and_directory_have_separate_touch_targets() {
    let mut a = blank();
    let mut renderer = Renderer::default();
    let mut canvas = Canvas::new(720, 1600);
    a.prefs.larger_text = true;
    a.clipboard = Some("https://example.org/".into());
    a.update(400);
    renderer.draw(&mut a, &mut canvas);
    assert_eq!(a.hits.at(68, 890), A::Providers);
    a.act(A::Providers);
    a.update(800);
    renderer.draw(&mut a, &mut canvas);
    for (i, provider) in Provider::ALL.into_iter().enumerate() {
        assert_eq!(a.hits.at(227, 1111 + 125 * i as i32), A::Provider(provider));
    }
    assert_eq!(a.hits.at(342, 1461), A::InstanceDirectory);
    a.act(A::Provider(Provider::SearXNG));
    a.update(1200);
    renderer.draw(&mut a, &mut canvas);
    assert_eq!(a.hits.at(552, 846), A::Key(Key::Paste));
    assert_eq!(a.hits.at(638, 1480), A::Key(Key::Enter));
}

#[test]
fn instance_directory_opens_separately_without_submitting_the_draft() {
    let mut a = blank();
    let first = open(&mut a, "example.org");
    a.act(A::Edit);
    a.editor.insert("private search");
    a.act(A::Providers);
    a.act(A::InstanceDirectory);
    assert_eq!(a.tabs.by_id(first).unwrap().url(), "https://example.org/");
    assert_eq!(a.tabs.current().unwrap().url(), "https://searx.space/");
    assert_eq!(a.prefs.provider, Some(Provider::DuckDuckGo));
    assert_eq!(loads(&a), 2);
}

#[test]
fn instance_paste_save_restore_and_forget() {
    let mut a = blank();
    a.editor.insert("blue & green");
    a.clipboard = Some("https://meta.example/tools/search?q=discard#frag".into());
    a.act(A::Providers);
    a.act(A::Provider(Provider::SearXNG));
    a.key(Key::Paste);
    a.key(Key::Enter);
    assert_eq!(a.panel, Panel::Search);
    assert_eq!(a.editor.value, "blue & green");
    assert!(a.save && a.engine.sent.is_empty());
    let json = a.prefs.encode();
    assert!(!json.contains("discard") && !json.contains("blue"));
    a.prefs = Profile::parse(&json);
    a.key(Key::Enter);
    assert_eq!(
        a.tabs.current().unwrap().url(),
        "https://meta.example/tools/search?q=blue+%26+green"
    );
    a.act(A::Settings);
    a.act(A::Providers);
    a.act(A::Provider(Provider::SearXNG));
    a.act(A::ForgetInstance);
    assert_eq!(a.panel, Panel::Providers);
    assert_eq!(a.prefs.provider, Some(Provider::DuckDuckGo));
    assert!(a.prefs.searx_endpoint.is_none());
}

#[test]
fn opening_dots_settle_and_partial_frames_match_full_redraws() {
    let mut app = blank();
    let mut renderer = Renderer::default();
    let mut screen = Canvas::new(720, 1600);
    app.update(0);
    renderer.draw(&mut app, &mut screen);
    let mut previous = screen.px.to_vec();
    for now in [220, 300, 450, 550, 680, 790, 920] {
        app.update(now);
        assert!(app.dirty);
        let damage = renderer.draw(&mut app, &mut screen);
        if now != 220 && now != 550 {
            assert!(damage.width() <= 180 && damage.height() <= 180);
        }
        assert!(screen.px[..] != previous[..], "frozen at {now} ms");
        previous.copy_from_slice(&screen.px);
        let mut reference = Canvas::new(720, 1600);
        Renderer::default().draw(&mut app, &mut reference);
        assert!(
            screen.px[..] == reference.px[..],
            "stale pixels at {now} ms"
        );
    }
    assert_eq!(screen.get(360, 337), 0xff302643);
    assert_eq!(screen.get(360, 382), 0xff6431d3);
    assert_eq!(app.delay(), 160); // Next caret blink, no flower timer.
    app.update(1000);
    assert!(!app.dirty);
}

#[test]
fn startup_accepts_input_immediately_and_respects_reduced_motion() {
    let mut app = blank();
    let mut renderer = Renderer::default();
    let mut screen = Canvas::new(720, 1600);
    app.update(0);
    renderer.draw(&mut app, &mut screen);
    app.key(Key::Char('v'));
    app.update(40);
    renderer.draw(&mut app, &mut screen);
    assert_eq!(app.editor.value, "v");
    assert_eq!(screen.get(360, 337), 0xff302643);
    app.key(Key::Delete);
    app.update(300);
    renderer.draw(&mut app, &mut screen);
    assert_eq!(screen.get(360, 337), 0xff302643);
    assert!(app.delay() > 100);

    let prefs = Profile {
        reduced_motion: true,
        ..Profile::default()
    };
    let mut reduced = App::new(Spy::default(), prefs);
    reduced.update(0);
    renderer.draw(&mut reduced, &mut screen);
    assert_eq!(screen.get(360, 337), 0xff302643);
    assert_eq!(screen.get(360, 382), 0xff6431d3);
    reduced.update(100);
    assert!(!reduced.dirty);
}

#[test]
fn flower_icon_requires_an_explicit_settings_action() {
    let mut a = blank();
    a.act(A::InstallFlower);
    assert!(!a.install_flower);
    a.act(A::Settings);
    assert!(!a.install_flower);
    a.act(A::InstallFlower);
    assert!(a.install_flower);
    assert!(!a.home);
}

#[test]
fn invalid_or_cancelled_instance_never_leaks_to_search() {
    let mut a = blank();
    a.editor.insert("draft");
    a.act(A::Providers);
    a.act(A::Provider(Provider::SearXNG));
    enter(&mut a, "https://secret@invalid.org");
    assert_eq!(a.panel, Panel::Instance);
    assert!(a.toast.is_some() && !a.save);
    a.key(Key::Escape);
    a.key(Key::Escape);
    assert_eq!(a.editor.value, "draft");
    assert_eq!(a.prefs.provider, Some(Provider::DuckDuckGo));
    a.prefs = Profile::parse(r#"{"provider":"SearXNG","searx_endpoint":"http://bad.org"}"#);
    a.prefs = Profile::parse(&a.prefs.encode());
    a.key(Key::Enter);
    assert_eq!(a.panel, Panel::Providers);
    assert!(a.engine.sent.is_empty());
    a.act(A::Provider(Provider::SearXNG));
    a.focus_changed(false);
    assert!(a.editor.value.is_empty());
}

#[test]
fn typing_and_choosing_a_provider_do_not_issue_requests() {
    let mut a = blank();
    a.editor.insert("deep blue & gold");
    a.act(A::Providers);
    assert_eq!(a.panel, Panel::Providers);
    a.act(A::Provider(Provider::Brave));
    assert!(a.tabs.all.is_empty());
    assert!(a.engine.sent.is_empty());
    assert_eq!(a.editor.value, "deep blue & gold");
    a.key(Key::Enter);
    assert_eq!(
        a.tabs.current().unwrap().url(),
        "https://search.brave.com/search?q=deep+blue+%26+gold"
    );
    assert_eq!(loads(&a), 1);
}

#[test]
fn pasted_invalid_destination_is_never_a_fallback_search() {
    let mut a = blank();
    a.prefs.provider = Some(Provider::Brave);
    enter(&mut a, "https://user:secret@example.org");
    assert!(a.engine.sent.is_empty());
    assert_eq!(a.panel, Panel::Search);
    assert_eq!(a.toast.as_ref().unwrap().0, "Check this address");
    assert!(!a.prefs.encode().contains("secret"));
}

#[test]
fn disabled_reader_keeps_the_menu_open_and_does_not_replace_page_info() {
    let mut app = blank();
    open(&mut app, "example.com");
    app.act(A::Menu);
    app.update(app.now + 1000);
    let mut canvas = Canvas::new(720, 1600);
    Renderer::default().draw(&mut app, &mut canvas);
    assert_eq!(app.hits.at(101, 1292), A::Idle);
    assert_eq!(app.hits.at(360, 1133), A::Info);
    assert_eq!(app.hits.at(274, 1292), A::Find);
    app.act(A::Reader);
    assert_eq!(app.panel, Panel::Menu);
    assert!(
        app.tabs
            .current()
            .unwrap()
            .current()
            .reader_scroll
            .is_none()
    );
}

#[test]
fn cancel_returns_to_invoking_surface_without_a_new_tab() {
    let mut a = blank();
    let id = open(&mut a, "example.com");
    for (how, panel) in [
        (A::Deck, Panel::Deck),
        (A::Menu, Panel::Menu),
        (A::Pins, Panel::Pins),
    ] {
        a.act(how);
        a.act(A::New);
        a.key(Key::Char('z'));
        a.key(Key::Escape);
        assert_eq!(a.panel, panel);
        assert!(a.editor.value.is_empty());
        assert_eq!(a.tabs.active(), Some(id));
    }
    assert_eq!(loads(&a), 1);
}

#[test]
fn previewing_is_free_and_selecting_reloads_once() {
    let mut a = blank();
    let t = open(&mut a, "violethue://tides");
    a.receive(t, Message::Scroll(1210));
    let c = open(&mut a, "violethue://coast");
    a.act(A::Deck);
    a.key(Key::Left);
    assert_eq!(a.deck, 0);
    assert_eq!(a.tabs.active(), Some(c));
    a.key(Key::Escape);
    assert_eq!(a.tabs.active(), Some(c));
    a.act(A::Edit);
    a.key(Key::Char('t'));
    assert_eq!(loads(&a), 2);
    a.act(A::Pick(t));
    assert_eq!(a.tabs.current().unwrap().current().scroll, 1210);
    assert_eq!(loads(&a), 3);
    assert_eq!(a.engine.sent.last().unwrap(), &(t, Request::Focus(true)));
}

#[test]
fn browser_keys_cannot_reach_a_background_form() {
    let mut a = blank();
    let first = open(&mut a, "first.com");
    a.receive(first, Message::Keyboard(true));
    assert!(a.keyboard);
    assert_eq!(a.viewport().height(), EDIT_BOTTOM - TOP);
    a.key(Key::Char('w'));
    a.act(A::Edit);
    a.key(Key::Char('x'));
    a.receive(first, Message::Keyboard(true));
    assert!(!a.keyboard);
    a.key(Key::Escape);
    assert_eq!(a.viewport().height(), PAGE_H);
    let other = open(&mut a, "second.com");
    a.receive(first, Message::Keyboard(true));
    assert_eq!(a.tabs.active(), Some(other));
    assert!(!a.keyboard);
    let typed = a
        .engine
        .sent
        .iter()
        .filter_map(|(_, r)| {
            if let Request::Text(s) = r {
                Some(s.as_str())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(typed, ["w"]);
}

#[test]
fn late_paint_title_and_keyboard_are_ignored_after_close() {
    let mut a = blank();
    let first = open(&mut a, "old.test");
    let second = open(&mut a, "new.test");
    a.act(A::Close(first));
    a.engine.queue = vec![
        (first, Message::Title("private".into())),
        (first, Message::Damage),
        (first, Message::Keyboard(true)),
        (first, Message::Link("https://other.test/".into())),
    ];
    a.update(730);
    assert_eq!(a.tabs.active(), Some(second));
    assert_eq!(a.tabs.current().unwrap().label(), "new.test");
    assert!(!a.keyboard);
    assert_eq!(loads(&a), 2);
}

#[test]
fn opening_twelve_unedited_pages_releases_old_layouts_without_prompts() {
    let mut a = blank();
    let first = open(&mut a, "a.org");
    for n in 2..=TAB_LIMIT {
        let id = open(&mut a, &format!("{n}.org"));
        assert_eq!(a.panel, Panel::Page);
        assert_eq!(a.tabs.active(), Some(id));
        assert_eq!(a.engine.live.len(), 1);
        assert_eq!(loads(&a), n);
    }
    assert_eq!(a.tabs.all.len(), TAB_LIMIT);
    assert_eq!(a.tabs.by_id(first).unwrap().status, Status::Paused);
    assert!(!a.engine.live.contains(&first));
    a.act(A::Pick(first));
    assert_eq!(a.panel, Panel::Page);
    assert_eq!(a.tabs.active(), Some(first));
    assert_eq!(loads(&a), TAB_LIMIT + 1);
    assert_eq!(a.engine.live.len(), 1);
}

#[test]
fn an_edited_page_is_never_thumbnailed_or_released_without_consent() {
    let mut a = blank();
    let first = open(&mut a, "draft.org");
    a.receive(first, Message::Keyboard(true));
    a.key(Key::Char('a'));
    a.receive(first, Message::Keyboard(false));
    a.act(A::Deck);
    a.center(0);
    let mut ui = Renderer::default();
    let mut canvas = Canvas::new(720, 1600);
    a.update(600);
    ui.draw(&mut a, &mut canvas);
    assert_ne!(canvas.get(218, 522), 0xff445566, "Form contents in preview");
    a.act(A::New);
    enter(&mut a, "c.org");
    assert_eq!(a.panel, Panel::Pause);
    assert_eq!(a.paused, Some(first));
    assert_eq!(loads(&a), 1);
    assert_eq!(a.engine.live, HashSet::from([first]));
    a.act(A::Dismiss);
    assert_eq!(a.tabs.active(), Some(first));
    a.act(A::New);
    enter(&mut a, "c.org");
    a.act(A::ConfirmPause);
    assert_eq!(a.tabs.all.len(), 2);
    assert_eq!(a.tabs.by_id(first).unwrap().status, Status::Paused);
    assert!(!a.engine.live.contains(&first));
}

#[test]
fn close_last_and_expiring_undo_restore_addresses_only() {
    let mut a = blank();
    let old = open(&mut a, "one.test");
    a.act(A::Close(old));
    assert!(a.tabs.current().is_none());
    assert_eq!(a.panel, Panel::Search);
    a.act(A::Undo);
    let new = a.tabs.active().unwrap();
    assert_ne!(new, old);
    assert_eq!(a.tabs.current().unwrap().url(), "https://one.test/");
    a.act(A::Close(new));
    a.update(UNDO_MS);
    a.act(A::Undo);
    assert!(a.tabs.all.is_empty());
}

#[test]
fn pins_are_explicit_and_clear_never_closes_tabs() {
    let mut a = blank();
    let id = open(&mut a, "https://one.test/?private=123");
    a.act(A::Save);
    a.act(A::Dismiss);
    assert!(a.prefs.pins.is_empty());
    a.act(A::Save);
    a.act(A::ConfirmPin);
    assert!(a.save);
    a.act(A::Pins);
    a.act(A::OpenPin(a.prefs.pins[0].url.clone()));
    assert_eq!(loads(&a), 1);
    a.act(A::Clear);
    a.act(A::Dismiss);
    assert_eq!(a.prefs.pins.len(), 1);
    a.act(A::Clear);
    a.act(A::ConfirmClear);
    assert_eq!(a.tabs.active(), Some(id));
    assert!(a.prefs.pins.is_empty());
}

#[test]
fn focus_loss_removes_editor_clipboard_and_previews() {
    let mut a = blank();
    let id = open(&mut a, "abc.example");
    a.act(A::Copy);
    assert!(a.clipboard.is_some());
    a.act(A::Edit);
    a.key(Key::Char('p'));
    a.focus_changed(false);
    assert!(a.clipboard.is_none() && a.editor.value.is_empty());
    assert_eq!(a.engine.trims, 1);
    assert!(a.invalidate_previews);
    a.key(Key::Char('x'));
    a.act(A::Close(id));
    assert!(a.editor.value.is_empty());
    a.engine.sent.clear();
    a.focus_changed(true);
    assert_eq!(a.tabs.active(), Some(id));
    assert_eq!(
        a.engine
            .sent
            .iter()
            .filter(|m| **m == (id, Request::Visible(true)))
            .count(),
        1
    );
    a.engine.sent.clear();
    a.low_memory();
    assert!(a.dirty && a.engine.sent.is_empty());
}

#[test]
fn redirects_and_stop_keep_url_and_history_consistent() {
    let mut a = blank();
    let id = open(&mut a, "a.test");
    a.act(A::Edit);
    enter(&mut a, "b.test");
    a.receive(id, Message::Location("https://c.test/".into()));
    a.receive(id, Message::Ready);
    a.act(A::Back);
    assert_eq!(a.tabs.current().unwrap().url(), "https://a.test/");
    a.act(A::Forward);
    assert_eq!(a.tabs.current().unwrap().url(), "https://c.test/");
    a.act(A::Reload);
    assert_eq!(a.tabs.current().unwrap().status, Status::Stopped);
    a.receive(id, Message::Ready);
    assert_eq!(a.tabs.current().unwrap().status, Status::Stopped);
}

#[test]
fn failed_create_or_renderer_crash_can_reload() {
    let mut a = blank();
    a.engine.fail_create = true;
    enter(&mut a, "valid.test");
    let id = a.tabs.active().unwrap();
    assert!(matches!(
        a.tabs.current().unwrap().status,
        Status::Failed(_)
    ));
    a.engine.fail_create = false;
    a.act(A::Reload);
    a.receive(id, Message::Error("Page process stopped"));
    assert_eq!(
        a.tabs.current().unwrap().status,
        Status::Failed("Page process stopped")
    );
    a.act(A::Reload);
    assert_eq!(loads(&a), 2);
}

#[test]
fn reduced_motion_is_immediate() {
    let mut a = blank();
    open(&mut a, "a.test");
    open(&mut a, "b.test");
    a.act(A::Deck);
    a.center(0);
    assert!(a.slide.moving(a.now));
    a.act(A::Pref(Pref::Motion));
    assert_eq!(a.slide.value(0), 0.);
    assert_eq!(a.sheet.value(0), 1.);
    a.center(1);
    assert_eq!(a.slide.value(0), 1.);
}

#[test]
fn card_expands_from_its_painted_bounds_before_the_page_receives_input() {
    let mut a = blank();
    let id = open(&mut a, "one.test");
    let mut ui = Renderer::default();
    let mut c = Canvas::new(720, 1600);
    a.act(A::Deck);
    a.update(300);
    ui.draw(&mut a, &mut c);
    let width = |canvas: &Canvas| {
        (0..720)
            .filter(|&x| canvas.get(x, 600) == 0xff445566)
            .count()
    };
    let mut previous = width(&c);
    assert_eq!(previous, 516);
    a.down(350, 600, 300);
    a.up(350, 600, 330);
    assert_eq!(a.panel, Panel::Page);
    a.engine.sent.clear();
    // The committed view can send damage before its preview has finished expanding.
    a.receive(id, Message::Damage);
    for elapsed in [50, 100, 150, 210] {
        a.update(300 + elapsed);
        assert!(a.dirty);
        ui.draw(&mut a, &mut c);
        let current = width(&c);
        assert!(previous < current && current < 720);
        previous = current;
        assert_eq!(a.hits.at(350, 600), A::Idle);
    }
    a.down(350, 600, 510);
    a.up(350, 600, 515);
    a.pinch(350, 600, 0.2);
    assert!(a.engine.sent.is_empty());
    a.update(600);
    assert!(a.dirty);
    ui.draw(&mut a, &mut c);
    assert_eq!(width(&c), 720);
    assert_eq!(a.hits.at(350, 600), A::Page);
    assert_eq!(a.hits.at(561, 1510), A::Deck);
    a.update(620);
    assert!(!a.dirty);
}

#[test]
fn a_sleeping_card_keeps_its_preview_during_one_restore() {
    let mut a = blank();
    let first = open(&mut a, "one.test");
    let mut ui = Renderer::default();
    let mut c = Canvas::new(720, 1600);
    a.act(A::Deck);
    a.update(300);
    ui.draw(&mut a, &mut c);
    a.act(A::New);
    ui.draw(&mut a, &mut c);
    enter(&mut a, "three.test");
    assert!(!a.engine.live.contains(&first));
    a.act(A::Deck);
    a.center(0);
    a.update(600);
    ui.draw(&mut a, &mut c);
    assert_eq!(loads(&a), 2);
    a.key(Key::Enter);
    a.engine.pending_first_paint = true;
    a.update(745);
    ui.draw(&mut a, &mut c);
    assert_eq!(a.tabs.active(), Some(first));
    assert_eq!(c.get(88, 600), 0xff445566);
    assert_eq!(loads(&a), 3);
    assert_eq!(a.engine.live.len(), 1);
    a.focus_changed(false);
    ui.draw(&mut a, &mut c);
    a.focus_changed(true);
    ui.draw(&mut a, &mut c);
    assert_ne!(c.get(88, 600), 0xff445566);
    assert_eq!(loads(&a), 4);
}

#[test]
fn tapping_a_visible_neighbor_selects_it_and_respects_reduce_motion() {
    for reduced in [false, true] {
        let mut a = blank();
        let first = open(&mut a, "first.test");
        open(&mut a, "second.test");
        a.prefs.reduced_motion = reduced;
        let mut ui = Renderer::default();
        let mut c = Canvas::new(720, 1600);
        a.act(A::Deck);
        a.update(400);
        ui.draw(&mut a, &mut c);
        assert_eq!(a.hits.at(73, 615), A::Center(0));
        a.down(73, 615, 400);
        a.up(73, 615, 445);
        assert_eq!(a.tabs.active(), Some(first));
        a.update(480);
        ui.draw(&mut a, &mut c);
        assert_eq!(a.sheet.moving(a.now), !reduced);
        assert_eq!(c.get(600, 615) == 0xff445566, reduced);
        a.low_memory();
        ui.draw(&mut a, &mut c);
        assert_eq!(c.get(600, 615), 0xff445566);
        assert_eq!(a.hits.at(600, 615), A::Page);
    }
}

#[test]
fn controls_and_swipes_follow_rendered_geometry() {
    let mut a = blank();
    let mut ui = Renderer::default();
    let mut frame = Canvas::new(720, 1600);
    let draw = |a: &mut App, ui: &mut Renderer, c: &mut Canvas| {
        a.update(a.now + 300);
        ui.draw(a, c);
    };
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(a.hits.at(158, 995), A::Guide);
    let first = open(&mut a, "a.org");
    a.act(A::Deck);
    draw(&mut a, &mut ui, &mut frame);
    a.act(A::New);
    draw(&mut a, &mut ui, &mut frame);
    let second = open(&mut a, "b.org");
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(frame.get(12, TOP + 10), 0xff112233);
    assert_eq!(a.hits.at(561, 1510), A::Deck);
    a.down(561, 1510, 10);
    a.up(561, 1510, 73);
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(a.panel, Panel::Deck);
    a.down(180, 510, 100);
    a.drag(588, 532, 280);
    a.up(588, 530, 320);
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(a.tabs.active(), Some(second));
    assert_eq!(a.deck, 0);
    assert_eq!(frame.get(290, 510), 0xff445566);
    a.down(285, 502, 380);
    a.up(285, 502, 400);
    assert_eq!(a.tabs.active(), Some(first));
    a.receive(first, Message::Ready);
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(frame.get(300, 360), 0xff445566);
    assert_eq!(a.hits.at(660, 1509), A::Menu);
    a.act(A::Menu);
    draw(&mut a, &mut ui, &mut frame);
    assert_eq!(a.hits.at(574, 1132), A::Save);
    assert_eq!(a.hits.at(279, 1292), A::Find);
    assert_eq!(a.hits.at(60, 49), A::Idle);
}

#[test]
fn page_swipe_does_not_send_click() {
    let mut a = blank();
    open(&mut a, "a.test");
    a.hits.add(a.viewport(), A::Page);
    a.down(190, 885, 100);
    a.drag(188, 340, 257);
    a.up(188, 340, 269);
    assert!(
        a.engine
            .sent
            .iter()
            .any(|(_, r)| matches!(r, Request::Scroll(..)))
    );
    assert!(
        !a.engine
            .sent
            .iter()
            .any(|(_, r)| matches!(r, Request::Tap(..)))
    );
}

#[test]
fn submit_never_implicitly_switches_tabs() {
    let mut a = blank();
    open(&mut a, "example.com");
    a.act(A::New);
    enter(&mut a, "example.com");
    assert_eq!(loads(&a), 2);
    assert_eq!(a.tabs.all.len(), 2);
    assert_eq!(a.tabs.suggestions("", &[]).len(), 1);
    assert_eq!(
        address::host(a.tabs.current().unwrap().url()),
        "example.com"
    );
}

#[test]
fn history_api_changes_do_not_need_a_load_finish_event() {
    let mut a = blank();
    let id = open(&mut a, "reader.test/book");
    a.receive(id, Message::Title("Field Notes".into()));
    a.receive(id, Message::Icon(Some(vec![0xaa; 1024])));
    for next in [
        "https://reader.test/book#coast",
        "https://reader.test/details",
    ] {
        a.receive(id, Message::Location(next.into()));
        let t = a.tabs.current().unwrap();
        assert_eq!(t.url(), next);
        assert_eq!(t.label(), "Field Notes");
        assert!(t.icon.is_some());
        assert!(t.back());
        assert!(!a.busy());
    }
    a.receive(id, Message::Location("https://other.test/".into()));
    let t = a.tabs.current().unwrap();
    assert_eq!(t.label(), "other.test");
    assert!(t.icon.is_none());
    a.receive(id, Message::Started);
    assert!(a.busy());
}

#[test]
fn a_partial_page_that_navigates_after_stop_cannot_keep_its_old_origin() {
    let mut a = blank();
    let id = open(&mut a, "initial.test");
    a.act(A::Reload);
    a.act(A::Reload);
    assert_eq!(a.tabs.current().unwrap().status, Status::Stopped);
    a.receive(id, Message::Location("https://next.test/".to_owned()));
    a.receive(id, Message::Ready);
    assert_eq!(a.tabs.current().unwrap().url(), "https://next.test/");
    assert_eq!(a.tabs.current().unwrap().status, Status::Ready);
}

#[test]
fn short_delete_and_repeated_delete_count_each_press_once() {
    let mut a = blank();
    for c in "abcde".chars() {
        a.key(Key::Char(c));
    }
    let key = Rect::new(0, 800, 90, 890);
    a.hits.add(key, A::Key(Key::Delete));
    a.down(30, 842, 0);
    a.update(435);
    a.up(30, 842, 435);
    assert_eq!(a.editor.value, "abcd");
    a.down(30, 842, 435);
    a.update(895);
    a.update(957);
    a.up(30, 842, 970);
    assert_eq!(a.editor.value, "ab");
}

#[test]
fn missing_view_ignores_text_and_background_redraw() {
    let mut a = blank();
    a.engine.fail_create = true;
    enter(&mut a, "none.test");
    a.key(Key::Char('x'));
    a.low_memory();
    a.focus_changed(false);
    a.focus_changed(true);
    assert!(a.engine.sent.is_empty());
}

#[test]
fn opening_a_failed_tab_cannot_allocate_past_the_live_view_limit() {
    let mut a = blank();
    a.engine.fail_create = true;
    enter(&mut a, "failed.test");
    let failed = a.tabs.active().unwrap();
    a.engine.fail_create = false;
    open(&mut a, "first.test");
    open(&mut a, "second.test");
    a.act(A::Pick(failed));
    assert_eq!(a.panel, Panel::Page);
    assert!(a.engine.live.is_empty());
    assert_eq!(a.tabs.active(), Some(failed));
    a.act(A::Reload);
    assert_eq!(a.panel, Panel::Page);
    assert!(a.engine.live.contains(&failed));
    assert_eq!(a.engine.live.len(), 1);
    assert_eq!(a.tabs.active(), Some(failed));
}

#[test]
fn a_tap_moves_the_caret_and_a_hold_selects_the_address() {
    let mut a = blank();
    let mut renderer = Renderer::default();
    let mut frame = Canvas::new(720, 1600);
    open(&mut a, "violethue://tides");
    a.act(A::Edit);
    a.update(300);
    renderer.draw(&mut a, &mut frame);
    let target = |a: &App, byte| {
        a.hits
            .targets
            .iter()
            .find(|target| a.hits.actions[target.index] == A::Caret(byte))
            .map(|t| ((t.rect.x0 + t.rect.x1) / 2, (t.rect.y0 + t.rect.y1) / 2))
            .unwrap()
    };
    let scheme = "violethue://".len();
    let (x, y) = target(&a, scheme);
    a.down(x, y, 300);
    a.up(x, y, 362);
    assert_eq!(a.editor.cursor, scheme);
    assert!(!a.editor.selected);
    a.key(Key::Char('潮'));
    assert_eq!(a.editor.value, "violethue://潮tides");
    let cursor = a.editor.cursor;
    a.act(A::Caret(scheme + 1));
    assert_eq!(
        a.editor.cursor, cursor,
        "A stale hit cannot split a character"
    );
    a.update(700);
    renderer.draw(&mut a, &mut frame);
    let (x, y) = target(&a, cursor);
    a.down(x, y, 700);
    a.up(x, y, 1200);
    assert!(a.editor.selected);
    a.key(Key::Char('z'));
    assert_eq!(a.editor.value, "z");
    assert_eq!(loads(&a), 1);
}

#[test]
fn focus_loss_forgets_the_paused_page_thumbnail() {
    check_paused_thumbnail(|a| {
        a.focus_changed(false);
        a.focus_changed(true);
    });
}

#[test]
fn low_memory_forgets_the_paused_page_thumbnail() {
    check_paused_thumbnail(App::low_memory);
}

fn check_paused_thumbnail(discard: impl FnOnce(&mut App)) {
    let mut a = blank();
    let mut ui = Renderer::default();
    let mut c = Canvas::new(720, 1600);
    let draw = |a: &mut App, ui: &mut Renderer, c: &mut Canvas| {
        a.update(a.now + 300);
        ui.draw(a, c);
    };
    let first = open(&mut a, "one.test");
    a.act(A::Deck);
    draw(&mut a, &mut ui, &mut c);
    a.act(A::New);
    draw(&mut a, &mut ui, &mut c);
    enter(&mut a, "three.test");
    assert_eq!(a.panel, Panel::Page);
    assert!(!a.engine.live.contains(&first));
    a.act(A::Deck);
    a.center(0);
    draw(&mut a, &mut ui, &mut c);
    assert_eq!(c.get(218, 522), 0xff445566, "First page still recognizable");
    discard(&mut a);
    a.act(A::Deck);
    a.center(0);
    draw(&mut a, &mut ui, &mut c);
    assert_ne!(
        c.get(218, 522),
        0xff445566,
        "Discarded thumbnail reappeared"
    );
    assert_eq!(
        a.engine.live.len(),
        1,
        "pressure leaves only the active page"
    );
}

#[test]
fn find_keeps_the_page_visible_but_sends_keys_only_to_the_field() {
    let mut app = blank();
    let first = open(&mut app, "one.test");
    app.engine.sent.clear();
    app.act(A::Find);
    app.key(Key::Char('n'));
    assert_eq!(
        app.engine.sent,
        [
            (first, Request::Focus(false)),
            (first, Request::Find("n".into(), 0))
        ]
    );
    app.act(A::Dismiss);
    app.engine.sent.clear();
    let second = open(&mut app, "two.test");
    assert!(!app.engine.live.contains(&first));
    assert!(app.engine.sent.contains(&(second, Request::Visible(true))));
    app.engine.sent.clear();
    app.act(A::Deck);
    assert!(app.engine.sent.contains(&(second, Request::Visible(false))));
    app.engine.sent.clear();
    app.center(0);
    assert!(app.engine.sent.is_empty());
    app.act(A::Pick(first));
    assert!(app.engine.sent.contains(&(first, Request::Visible(true))));
}

#[test]
fn site_navigation_opens_only_for_the_active_tab_and_releases_links() {
    let mut a = blank();
    let other = open(&mut a, "other.test");
    let id = open(&mut a, "reader.test");
    let target = "https://reader.test/latest";
    let menu = || Message::SiteMenu(vec![("Latest".to_string(), target.to_string())].into());
    a.receive(other, menu());
    assert_eq!(a.panel, Panel::Page);
    a.receive(id, menu());
    assert_eq!(a.panel, Panel::Navigation);
    let mut r = Renderer::default();
    let mut c = Canvas::new(720, 1600);
    a.update(900);
    r.draw(&mut a, &mut c);
    assert_eq!(a.hits.at(244, 1372), A::SiteLink(0));
    a.act(A::Back);
    assert!(a.site_links.is_none());
    a.act(A::SiteLink(0));
    assert_ne!(a.tabs.current().unwrap().url(), target);
    a.receive(id, menu());
    a.act(A::SiteLink(0));
    assert_eq!(a.panel, Panel::Page);
    assert!(a.site_links.is_none());
    assert_eq!(a.tabs.active(), Some(id));
    assert_eq!(a.tabs.current().unwrap().url(), target);
}

#[test]
fn held_link_requires_a_choice_and_never_also_clicks() {
    let mut a = blank();
    let original = open(&mut a, "reader.test");
    let target = "https://other.test/article";
    a.hits.add(a.viewport(), A::Page);
    a.engine.sent.clear();
    a.down(201, 412, 0);
    a.update(465);
    a.update(900);
    a.up(201, 412, 900);
    assert_eq!(
        a.engine.sent,
        [(original, Request::InspectLink(201, 412 - TOP))]
    );
    a.receive(original, Message::LinkTarget(target.into()));
    assert_eq!(a.panel, Panel::Link);
    assert_eq!(a.link_target.as_deref(), Some(target));
    assert_eq!(loads(&a), 0);
    let mut renderer = Renderer::default();
    let mut canvas = Canvas::new(720, 1600);
    renderer.draw(&mut a, &mut canvas);
    a.update(1150);
    renderer.draw(&mut a, &mut canvas);
    assert_eq!(a.hits.at(500, 1466), A::OpenLink);
    assert_eq!(a.hits.at(156, 1466), A::Copy);
    a.act(A::Copy);
    assert_eq!(a.clipboard.as_deref(), Some(target));
    assert!(a.link_target.is_none());
    assert_eq!(a.tabs.active(), Some(original));
    renderer.draw(&mut a, &mut canvas);
    a.down(80, 420, 1150);
    a.up(80, 420, 1800);
    a.receive(original, Message::LinkTarget(target.into()));
    a.act(A::OpenLink);
    assert_eq!(a.tabs.current().unwrap().url(), target);
    assert_eq!(
        a.tabs.by_id(original).unwrap().url(),
        "https://reader.test/"
    );
    assert_eq!(a.tabs.all.len(), 2);
    assert!(a.link_target.is_none());
}

#[test]
fn stale_context_and_disallowed_targets_cannot_open_browser_ui() {
    let mut a = blank();
    let original = open(&mut a, "reader.test");
    let id = open(&mut a, "news.test");
    let target = || Message::LinkTarget("https://other.test/".into());
    a.receive(id, target());
    assert_eq!(a.panel, Panel::Page);
    a.hits.add(a.viewport(), A::Page);
    a.down(202, 210, 10);
    a.up(202, 210, 700);
    a.receive(original, target());
    a.receive(id, Message::LinkTarget("file:///etc/hosts".into()));
    a.receive(id, Message::LinkTarget("javascript:alert(1)".into()));
    a.receive(id, Message::LinkTarget("violethue://guide".into()));
    assert!(a.link_target.is_none());
    a.update(4000);
    a.receive(id, target());
    assert_eq!(a.panel, Panel::Page);
    a.down(202, 210, 4100);
    a.up(202, 210, 5000);
    a.act(A::Deck);
    a.act(A::Dismiss);
    a.receive(id, target());
    assert!(a.link_target.is_none());
    assert_eq!(a.panel, Panel::Page);
}

#[test]
fn slow_page_keeps_input_and_damage_live_while_it_slows_its_animation() {
    for reduced in [true, false] {
        let mut app = blank();
        app.prefs.reduced_motion = reduced;
        app.engine.pending_first_paint = true;
        enter(&mut app, "first.test");
        let id = app.tabs.active().unwrap();
        let t = violethue::browser::LONG_LOAD_MS;
        app.update(t - 1);
        app.dirty = false;
        app.update(t);
        assert!(app.dirty);
        let mut surface = Canvas::new(720, 1600);
        let mut renderer = Renderer::default();
        let first = renderer.draw(&mut app, &mut surface);
        assert_eq!((first.y0, first.y1), (0, 1600));
        assert_eq!(app.hits.at(360, 887), A::Reload);
        app.update(t + 1);
        assert!(!app.dirty);
        app.update(t + 125);
        assert_eq!(app.dirty, !reduced);
        if !reduced {
            let before = surface.px[..720 * 1442].to_vec();
            let damage = renderer.draw(&mut app, &mut surface);
            assert_eq!((damage.y0, damage.y1), (1442, 1600));
            assert_eq!(before, surface.px[..720 * 1442]);
            assert_eq!(app.hits.at(360, 887), A::Reload);
        }
        app.dirty = false;
        app.engine.queue.push((id, Message::Damage));
        app.update(t + 250);
        assert!(app.dirty);
        let damage = renderer.draw(&mut app, &mut surface);
        assert_eq!((damage.y0, damage.y1), (0, 1600));
        app.act(A::Reload);
        assert_eq!(app.tabs.current().unwrap().status, Status::Stopped);
        assert!(
            app.engine
                .sent
                .iter()
                .any(|v| matches!(v, (_, Request::Stop)))
        );
    }
}

#[test]
fn caret_blinks_update_only_the_insertion_point_and_match_full_frames() {
    for query in [
        "",
        "coast",
        "https://example.org/a-long-address-with-a-caret-at-the-end",
    ] {
        let mut app = blank();
        for ch in query.chars() {
            app.key(Key::Char(ch));
        }
        let mut ui = Renderer::default();
        let mut canvas = Canvas::new(720, 1600);
        app.update(1380);
        ui.draw(&mut app, &mut canvas);
        let initial = canvas.px.to_vec();
        let hits = app.hits.actions.clone();
        assert_eq!(app.delay(), 240);
        for now in [1620, 2160, 2700, 3240] {
            app.update(now);
            assert!(app.dirty);
            let rect = ui.draw(&mut app, &mut canvas);
            assert_eq!((rect.width(), rect.height()), (4, 48));
            assert_eq!(app.hits.actions, hits);
            let mut reference = Canvas::new(720, 1600);
            Renderer::default().draw(&mut app, &mut reference);
            assert!(
                reference.px[..] == canvas.px[..],
                "incorrect caret at {now}"
            );
            assert_eq!(canvas.px[..] == initial[..], (now / 540) % 2 == 0);
        }
        app.key(Key::Char('d'));
        app.update(3780);
        let damage = ui.draw(&mut app, &mut canvas);
        assert_eq!((damage.width(), damage.height()), (720, 1600));
    }
}

#[test]
fn reduced_motion_and_selections_do_not_repaint_an_idle_caret() {
    let mut a = blank();
    a.prefs.reduced_motion = true;
    a.update(300);
    a.dirty = false;
    a.update(540);
    assert!(!a.dirty);
    a.prefs.reduced_motion = false;
    a.key(Key::Char('z'));
    a.act(A::SelectAddress);
    a.dirty = false;
    a.update(1080);
    assert!(!a.dirty);
}

#[test]
fn ad_blocking_defaults_persist_and_individual_switches_survive_pausing() {
    use engine::shield::Protection;
    use violethue::browser::Filter;
    let on = Protection::default();
    assert!(on.enabled && on.ads && on.trackers && on.redirects && on.clean_links && on.cosmetic);
    let mut a = App::new(Spy::default(), Profile::parse("{}"));
    assert_eq!(a.engine.protection, Some(on));
    let mut renderer = Renderer::default();
    let mut canvas = Canvas::new(720, 1600);
    a.prefs.reduced_motion = true;
    a.prefs.larger_text = true;
    a.act(A::Settings);
    renderer.draw(&mut a, &mut canvas);
    assert_eq!(a.hits.at(220, 750), A::Shield);
    a.act(A::Shield);
    renderer.draw(&mut a, &mut canvas);
    for (filter, y) in [
        (Filter::Master, 588),
        (Filter::Ads, 841),
        (Filter::Trackers, 957),
        (Filter::Redirects, 1073),
        (Filter::CleanLinks, 1189),
        (Filter::Cosmetic, 1305),
    ] {
        let action = A::ToggleProtection(filter);
        assert_eq!(a.hits.at(620, y), action);
        if filter == Filter::Master {
            continue;
        }
        a.act(action.clone());
        let mut expected = on;
        match filter {
            Filter::Ads => expected.ads = false,
            Filter::Trackers => expected.trackers = false,
            Filter::Redirects => expected.redirects = false,
            Filter::CleanLinks => expected.clean_links = false,
            Filter::Cosmetic => expected.cosmetic = false,
            Filter::Master => unreachable!(),
        }
        assert_eq!(a.engine.protection, Some(expected));
        a.act(action);
    }
    a.act(A::ToggleProtection(Filter::Trackers));
    a.act(A::ToggleProtection(Filter::Master));
    a.act(A::ToggleProtection(Filter::Ads));
    let prefs = Profile::parse(&a.prefs.encode());
    assert_eq!(
        prefs.protection,
        Protection {
            enabled: false,
            trackers: false,
            ..on
        }
    );
    let mut reopened = App::new(Spy::default(), prefs);
    assert_eq!(reopened.engine.protection, Some(a.prefs.protection));
    reopened.act(A::Shield);
    reopened.act(A::ToggleProtection(Filter::Master));
    assert_eq!(
        reopened.engine.protection,
        Some(Protection {
            trackers: false,
            ..on
        })
    );
}

#[test]
fn leaving_releases_every_document_and_restores_only_the_current_position() {
    let mut app = blank();
    let old = open(&mut app, "old.test");
    let current = open(&mut app, "current.test");
    app.receive(current, Message::Scroll(867));
    app.focus_changed(false);
    app.focus_changed(false);
    app.update(100_000);
    assert_eq!(app.live_count(), 0);
    assert!(app.engine.live.is_empty());
    assert_eq!(app.engine.trims, 1);
    assert_eq!(loads(&app), 2);
    app.focus_changed(true);
    app.focus_changed(true);
    assert_eq!(app.engine.live, HashSet::from([current]));
    assert_eq!(app.tabs.by_id(old).unwrap().status, Status::Paused);
    assert_eq!(loads(&app), 3);
    assert!(
        app.engine
            .sent
            .contains(&(current, Request::Load("https://current.test/".into(), 867)))
    );
}

#[test]
fn home_warns_about_drafts_and_releases_after_consent() {
    let mut app = blank();
    let id = open(&mut app, "form.test");
    app.receive(id, Message::Keyboard(true));
    app.key(Key::Char('z'));
    app.act(A::Home);
    assert_eq!(app.panel, Panel::Pause);
    assert!(!app.home);
    app.act(A::Dismiss);
    assert_eq!(app.live_count(), 1);
    app.act(A::Home);
    app.act(A::ConfirmPause);
    assert!(app.home);
    assert_eq!(app.live_count(), 0);
}

#[test]
fn dismiss_after_closing_active_card_restores_the_selected_neighbor_once() {
    let mut app = blank();
    let first = open(&mut app, "first.test");
    let second = open(&mut app, "second.test");
    app.act(A::Deck);
    app.act(A::Close(second));
    assert_eq!(app.live_count(), 0);
    app.act(A::Dismiss);
    assert_eq!(app.engine.live, HashSet::from([first]));
    assert_eq!(loads(&app), 3);
}

#[test]
fn permission_prompt_keeps_an_inflight_request_but_home_releases_it() {
    let mut a = blank();
    enter(&mut a, "first.test");
    let id = a.tabs.active().unwrap();
    a.focus_lost(true);
    assert!(!a.focused);
    a.focus_changed(true);
    assert_eq!(loads(&a), 1);
    assert_eq!(a.engine.live, HashSet::from([id]));
    a.focus_lost(true);
    a.focus_changed(false);
    assert_eq!(a.live_count(), 0);
    a.focus_changed(true);
    assert_eq!(loads(&a), 2);
}

#[test]
fn site_switch_follows_the_top_level_host_and_rejects_stale_taps() {
    let mut app = blank();
    let id = open(&mut app, "one.test");
    app.prefs.reduced_motion = true;
    app.act(A::Shield);
    Renderer::default().draw(&mut app, &mut Canvas::new(720, 1600));
    let tap = app.hits.at(620, 721);
    assert_eq!(tap, A::ToggleSite("one.test".into()));
    app.act(tap.clone());
    let prefs = Profile::parse(&app.prefs.encode());
    assert_eq!(prefs.allowed_sites, ["one.test"]);
    assert!(prefs.protection.enabled);
    app.receive(id, Message::Location("https://two.test/".into()));
    app.act(tap);
    assert_eq!(app.prefs.allowed_sites, ["one.test"]);
    assert_eq!(
        address::site("https://ONE.test.:443/a?b").as_deref(),
        Some("one.test")
    );
    assert!(
        !prefs
            .protection
            .for_host("one.test", &prefs.allowed_sites)
            .enabled
    );
    assert!(
        prefs
            .protection
            .for_host("two.one.test", &prefs.allowed_sites)
            .enabled
    );
    assert!(
        prefs
            .protection
            .for_host("two.test", &prefs.allowed_sites)
            .enabled
    );
    assert!(address::site("violethue://guide").is_none());
}
