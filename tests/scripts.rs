#![cfg(feature = "full")]
use violethue::{
    browser::{Action, Browser, Panel},
    edit::Key,
    tabs::Status,
    web::{Backend, Engine, ScriptState},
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
