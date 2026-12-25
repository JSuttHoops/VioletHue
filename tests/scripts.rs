#![cfg(feature = "full")]
use violethue::{
    browser::{Action, Browser, LONG_LOAD_MS, PAGE_H, Panel},
    edit::Key,
    tabs::Status,
    ui::Renderer,
    web::{Backend, Engine, Message, ScriptState},
};

fn enter(app: &mut Browser<Backend>, url: &str) {
    for c in url.chars() {
        app.key(Key::Char(c));
    }
    app.key(Key::Enter);
}

#[test]
fn cold_navigation_does_not_wait_or_create_another_tab() {
    let mut app = Browser::new(Backend::new(), Default::default());
    enter(&mut app, "violethue://check");
    for tick in 1..2000 {
        app.update(tick);
        if !app.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(app.tabs.current().unwrap().status, Status::Ready);
    assert!(!app.tabs.current().unwrap().script);
    assert_eq!(app.tabs.all.len(), 1);
}

#[test]
fn lightweight_override_and_auto_use_the_same_tab() {
    let mut app = Browser::new(Backend::new(), Default::default());
    enter(&mut app, "violethue://guide");
    let first = app.tabs.active().unwrap();
    for expected in [true, false] {
        app.act(Action::Menu);
        app.act(Action::ToggleEngine);
        assert_eq!(app.panel, Panel::Page);
        assert_eq!(app.tabs.active(), Some(first));
        assert_eq!(app.tabs.current().unwrap().lightweight, expected);
        assert_eq!(app.tabs.all.len(), 1);
    }
}

// Attach a real, empty script slot without starting the ARM64 library on the host.
fn pending_script() -> Browser<Backend> {
    let mut app = Browser::new(Backend::new(), Default::default());
    enter(&mut app, "violethue://check");
    let id = app.tabs.active().unwrap();
    app.engine.close(id);
    assert!(app.engine.create_script(id, PAGE_H));
    app.tabs.current_mut().unwrap().script = true;
    app
}

#[test]
fn a_blank_script_load_offers_a_fallback_only_after_the_slow_load_threshold() {
    let mut app = pending_script();
    let mut canvas = engine::violet::Canvas::new(720, 1600);
    let mut ui = Renderer::default();
    app.update(LONG_LOAD_MS - 1);
    ui.draw(&mut app, &mut canvas);
    assert_eq!(app.hits.at(360, 1000), Action::Idle);
    app.update(LONG_LOAD_MS);
    ui.draw(&mut app, &mut canvas);
    assert_eq!(app.hits.at(360, 880), Action::Reload);
    assert_eq!(app.hits.at(360, 1000), Action::ToggleEngine);
}

#[test]
fn a_failed_script_tab_ignores_restoration_until_the_user_chooses() {
    let mut app = pending_script();
    let id = app.tabs.active().unwrap();
    app.receive(id, Message::History(3));
    app.receive(id, Message::Keyboard(true));
    app.key(Key::Char('x'));
    app.receive(id, Message::Error("Page process stopped"));
    app.receive(id, Message::Started);
    app.receive(id, Message::Location("https://stale.test/".into()));
    app.receive(id, Message::Ready);
    app.act(Action::Deck);
    app.act(Action::Pick(id));
    let tab = app.tabs.current().unwrap();
    assert_eq!(tab.status, Status::Failed("Page process stopped"));
    assert_eq!(tab.history_flags, None);
    assert_eq!(tab.url(), "violethue://check");
    assert!(!app.keyboard);
    app.update(1000);
    let mut canvas = engine::violet::Canvas::new(720, 1600);
    Renderer::default().draw(&mut app, &mut canvas);
    assert_eq!(app.hits.at(360, 880), Action::Reload);
    let fallback = app.hits.at(360, 1000);
    assert_eq!(fallback, Action::ToggleEngine);
    app.act(fallback);
    let tab = app.tabs.current().unwrap();
    assert_eq!(tab.id, id);
    assert_eq!(tab.url(), "violethue://check");
    assert!(tab.lightweight && !tab.script && tab.loading());
}

#[test]
fn unsupported_host_preserves_lightweight_browsing() {
    let mut app = Browser::new(Backend::new(), Default::default());
    app.engine.preload();
    app.engine.preload();
    enter(&mut app, "violethue://guide");
    for tick in 1..2000 {
        app.update(tick);
        if matches!(app.engine.scripts(), ScriptState::Failed(_)) && !app.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(matches!(app.engine.scripts(), ScriptState::Failed(_)));
    assert_eq!(app.tabs.current().unwrap().status, Status::Ready);
}

#[test]
fn pending_script_and_lightweight_pages_never_coexist_even_on_restore() {
    let mut app = pending_script();
    let script = app.tabs.active().unwrap();
    assert!(!app.engine.create(99, PAGE_H));
    app.act(Action::New);
    enter(&mut app, "violethue://guide");
    let lite = app.tabs.active().unwrap();
    assert_ne!(lite, script);
    assert_eq!(app.tabs.by_id(script).unwrap().status, Status::Paused);
    assert!(!app.engine.create_script(script, PAGE_H));
    app.act(Action::Pick(script));
    assert_eq!(app.tabs.by_id(lite).unwrap().status, Status::Paused);
    assert_eq!(app.live_count(), 1);
    app.focus_changed(false);
    assert_eq!(app.live_count(), 0);
    assert!(app.engine.create(99, PAGE_H));
    app.engine.close(99);
    app.focus_changed(true);
    assert_eq!(app.live_count(), 1);
    assert!(app.tabs.current().unwrap().script);
    assert!(!app.engine.create(99, PAGE_H));
}
