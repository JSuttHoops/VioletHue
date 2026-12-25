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
fn script_mode_is_explicit_and_survives_undo() {
    let mut app = Browser::new(Backend::new(), Default::default());
    enter(&mut app, "violethue://guide");
    let id = app.tabs.active().unwrap();
    assert!(!app.tabs.current().unwrap().script);
    assert!(!app.can_zoom());
    app.act(Action::Menu);
    app.act(Action::ToggleEngine);
    let full = app.tabs.active().unwrap();
    assert_ne!(id, full);
    assert!(app.tabs.current().unwrap().script);
    assert!(app.can_zoom());
    app.act(Action::Close(full));
    app.act(Action::Undo);
    assert!(app.tabs.current().unwrap().script);
    app.act(Action::Menu);
    app.act(Action::ToggleEngine);
    assert!(!app.tabs.current().unwrap().script);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://guide");
}

#[test]
fn second_script_tab_pauses_the_first() {
    let mut app = Browser::new(Backend::new(), Default::default());
    enter(&mut app, "violethue://check");
    let first = app.tabs.active().unwrap();
    app.act(Action::New);
    enter(&mut app, "violethue://check");
    assert_eq!(app.panel, Panel::Page);
    assert_eq!(app.tabs.by_id(first).unwrap().status, Status::Paused);
    assert!(app.tabs.current().unwrap().script);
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
