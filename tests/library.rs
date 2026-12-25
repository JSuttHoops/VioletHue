use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use violethue::{
    browser::{Action, Browser},
    library::Library,
    profile::Profile,
    tabs::Status,
    web::{Backend, Engine},
};

const URL: &str = "violethue://coast";
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "vh-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn library(&self) -> Library {
        Library::open(&self.0).unwrap()
    }
    fn app(&self) -> Browser<Backend> {
        Browser::with_library(Backend::new(), self.library())
    }
    fn slots(&self) -> [String; 2] {
        ["pr.a", "pr.b"].map(|s| fs::read_to_string(self.0.join(s)).unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn migrate_sdk_journal_and_finish_interrupted_clear() {
    let f = Fixture::new();
    let mut profile = Profile {
        larger_text: true,
        ..Default::default()
    };
    profile.add("https://example.org/private", "Sensitive");
    fs::write(
        f.0.join("pr.b"),
        format!("V1:7\n{}\nEND\n", profile.encode()),
    )
    .unwrap();
    fs::write(f.0.join("pr.a"), "V1:8\n{bad}\nEND\n").unwrap();
    assert_eq!(f.library().profile().pins, profile.pins);
    profile.pins.clear();
    fs::write(
        f.0.join("pr.a"),
        format!("V1:9\n{}\nEND\n", profile.encode()),
    )
    .unwrap();
    fs::write(f.0.join("7.read"), b"orphan").unwrap();
    fs::write(f.0.join("unrelated"), b"keep").unwrap();
    let app = f.app();
    assert!(app.prefs.pins.is_empty() && app.prefs.larger_text);
    assert!(f.slots().iter().all(|s| !s.contains("private")));
    assert!(!f.0.join("7.read").exists());
    assert!(f.0.join("unrelated").exists());
    fs::write(f.0.join("pr.a"), "V1:11\n").unwrap();
    assert!(f.library().profile().pins.is_empty());
}

#[test]
fn article_is_bounded_address_bound_and_checked() {
    let f = Fixture::new();
    let mut lib = f.library();
    let mut prefs = Profile::default();
    prefs.add(URL, "Coast");
    assert!(lib.download(URL, &"a".repeat(96 * 1024 + 1)).is_err());
    let id = lib.download(URL, "Article").unwrap();
    prefs.pins[0].offline = Some(id);
    lib.save(&prefs).unwrap();
    assert_eq!(f.library().article(id, URL).as_deref().unwrap(), "Article");
    assert!(lib.article(id, "https://elsewhere.org/").is_err());
    assert!(
        !fs::read_to_string(f.0.join("pr.a"))
            .unwrap()
            .contains("Article")
    );
    fs::write(f.0.join(format!("{id}.read")), b"incomplete").unwrap();
    let mut app = f.app();
    app.act(Action::OpenPin(URL.into()));
    assert!(matches!(
        app.tabs.current().unwrap().status,
        Status::Failed(_)
    ));
    assert!(!app.engine.has_work());
    app.act(Action::Remove(URL.into()));
    assert!(f.library().profile().pins.is_empty());
    assert!(!f.0.join(format!("{id}.read")).exists());
}

#[test]
fn failed_commit_does_not_report_a_successful_clear() {
    let f = Fixture::new();
    let mut prefs = Profile::default();
    prefs.add(URL, "Coast");
    f.library().save(&prefs).unwrap();
    let mut app = f.app();
    fs::create_dir(f.0.join("pr.b")).unwrap();
    app.act(Action::Clear);
    app.act(Action::ConfirmClear);
    assert!(app.prefs.pinned(URL));
    assert!(app.toast.unwrap().0.contains("couldn’t be saved"));
}

#[test]
fn offline_http_address_and_undo_never_start_an_online_load() {
    let f = Fixture::new();
    let mut lib = f.library();
    let mut prefs = Profile::default();
    let url = "https://example.invalid/article";
    prefs.add(url, "Downloaded");
    let copy = lib
        .download(url, "<body><h1>Downloaded</h1><p>Offline test</p>")
        .unwrap();
    prefs.pins[0].offline = Some(copy);
    lib.save(&prefs).unwrap();
    let mut app = f.app();
    app.act(Action::OpenPin(url.into()));
    app.update(30);
    assert!(!app.engine.has_work());
    let tab = app.tabs.current().unwrap();
    assert_eq!(tab.status, Status::Ready);
    let id = tab.id;
    app.act(Action::Close(id));
    app.act(Action::Undo);
    app.update(60);
    assert!(!app.engine.has_work());
    assert_eq!(app.tabs.current().unwrap().current().offline, Some(copy));
    app.act(Action::Remove(url.into()));
    let id = app.tabs.active().unwrap();
    app.act(Action::Close(id));
    app.act(Action::Undo);
    assert!(app.tabs.all.is_empty() && !app.engine.has_work());
}

#[test]
fn failed_download_keeps_only_the_link_and_reduced_motion_snaps() {
    let f = Fixture::new();
    let mut app = f.app();
    app.prefs.reduced_motion = true;
    for c in URL.chars() {
        app.key(violethue::edit::Key::Char(c));
    }
    app.key(violethue::edit::Key::Enter);
    app.act(Action::Save);
    app.act(Action::ToggleDownload);
    assert!(!app.download);
    app.act(Action::Dismiss);
    for _ in 0..500 {
        app.update(app.now + 10);
        if !app.busy() && !app.engine.has_work() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    app.act(Action::Save);
    app.act(Action::ToggleDownload);
    assert!(app.download && !app.download_slide.moving(app.now));
    fs::create_dir(f.0.join("1.read")).unwrap();
    app.act(Action::ConfirmPin);
    assert_eq!(app.toast.unwrap().0, "Pinned · Download failed");
    assert_eq!(f.library().profile().pins[0].offline, None);
}

#[test]
fn pin_download_offline_restore_history_and_clear() {
    let f = Fixture::new();
    let mut app = f.app();
    for c in URL.chars() {
        app.key(violethue::edit::Key::Char(c));
    }
    app.key(violethue::edit::Key::Enter);
    let settle = |app: &mut Browser<Backend>| {
        for _ in 0..1000 {
            app.update(app.now + 10);
            if !app.engine.has_work() && !app.busy() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        panic!("page load timed out");
    };
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().url(), URL);
    app.act(Action::Save);
    assert!(app.can_download() && !app.download);
    app.act(Action::ToggleDownload);
    app.update(app.now + 70);
    assert!((0.01..0.99).contains(&app.download_slide.value(app.now)));
    app.act(Action::Dismiss);
    assert!(f.library().profile().pins.is_empty());
    app.act(Action::Save);
    assert!(!app.download);
    app.act(Action::ConfirmPin);
    assert_eq!(f.library().profile().pins[0].offline, None);
    app.act(Action::Save);
    assert!(f.library().profile().pins.is_empty());
    app.act(Action::Save);
    app.act(Action::ToggleDownload);
    app.act(Action::ConfirmPin);
    let id = f.library().profile().pins[0].offline.unwrap();
    let text = f.library().article(id, URL).unwrap();
    assert!(text.contains("<a ") && !text.contains("<img "));
    drop(app);
    let mut app = f.app();
    app.act(Action::OpenPin(URL.into()));
    assert!(!app.engine.has_work());
    settle(&mut app);
    let tab = app.tabs.current().unwrap();
    assert_eq!(tab.current().offline, Some(id));
    assert!(tab.current().reader_scroll.is_some());
    app.act(Action::Reader);
    settle(&mut app);
    assert!(app.tabs.current().unwrap().current().offline.is_none());
    app.act(Action::Back);
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().current().offline, Some(id));
    app.act(Action::Reload);
    settle(&mut app);
    app.act(Action::Clear);
    app.act(Action::ConfirmClear);
    assert!(app.tabs.current().is_some());
    assert!(f.library().profile().pins.is_empty());
    assert!(!f.0.join(format!("{id}.read")).exists());
    assert!(f.slots().iter().all(|s| !s.contains(URL)));
}
