//! Offline stock-image tests that go through the actual Violet HTML parser,
//! asynchronous delivery, image decoder, layout, browser controller and UI.
use engine::violet::Canvas;
use std::time::{Duration, Instant};
use violethue::{
    browser::{Action as A, Browser, H, Panel, W},
    edit::Key,
    profile::Profile,
    tabs::Status,
    ui::Renderer,
    web::{Backend, Engine, Request},
};

type App = Browser<Backend>;
fn start() -> App {
    App::new(Backend::new(), Profile::default())
}
fn settle(app: &mut App) {
    let start = Instant::now();
    loop {
        app.update(app.now + 1);
        if !app.engine.has_work() && !app.busy() {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "Waiting for {:?}",
            app.tabs.current()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(app.tabs.current().unwrap().status, Status::Ready);
}
fn visit(app: &mut App, url: &str) {
    if app.panel != Panel::Search {
        app.act(A::Edit);
    }
    for c in url.chars() {
        app.key(Key::Char(c));
    }
    app.key(Key::Enter);
}
#[test]
fn guide_follows_a_real_link_and_restores_history() {
    let mut app = start();
    let mut ui = Renderer::default();
    let mut canvas = Canvas::new(W as usize, H as usize);
    app.act(A::Guide);
    settle(&mut app);
    assert!(app.tabs.current().unwrap().label().contains("Lighthouse"));
    ui.draw(&mut app, &mut canvas);
    let sample = |x: usize, y: usize| canvas.px[y * W as usize + x] & 0xffffff;
    assert_eq!(sample(30, 96), 0xfaf8f1);
    app.down(212, 770, 100);
    app.up(212, 770, 140);
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://coast");
    app.act(A::Back);
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://guide");
    app.act(A::Forward);
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://coast");
}

#[test]
fn replacement_discards_in_flight_markup_and_images() {
    let mut app = start();
    for i in 0..6 {
        visit(
            &mut app,
            if i % 2 == 0 {
                "violethue://guide"
            } else {
                "violethue://night"
            },
        );
    }
    visit(&mut app, "violethue://tides");
    settle(&mut app);
    assert_eq!(app.tabs.all.len(), 1);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://tides");
    assert!(
        app.tabs
            .current()
            .unwrap()
            .label()
            .to_lowercase()
            .contains("tide")
    );
    app.act(A::Find);
    for c in "tide".chars() {
        app.key(Key::Char(c));
    }
    app.update(app.now + 1);
    let (at, count) = app.tabs.current().unwrap().find.unwrap();
    assert_eq!(at, 1);
    assert!(count >= 2);
    app.act(A::Match(-1));
    app.update(app.now + 1);
    assert_eq!(app.tabs.current().unwrap().find, Some((count, count)));
}

#[test]
fn resume_preserves_reading_position_across_initial_resize() {
    let mut app = start();
    visit(&mut app, "violethue://guide");
    settle(&mut app);
    let first = app.tabs.active().unwrap();
    app.engine.send(first, Request::Scroll(300, 500, 0, 420));
    app.update(app.now + 1);
    let saved = app.tabs.current().unwrap().current().scroll;
    assert_eq!(saved, 420);
    for name in ["coast", "night"] {
        app.act(A::New);
        visit(&mut app, &format!("violethue://{name}"));
        assert_eq!(app.panel, Panel::Page);
        settle(&mut app);
    }
    assert_eq!(app.tabs.by_id(first).unwrap().status, Status::Paused);
    app.act(A::Pick(first));
    assert_eq!(app.panel, Panel::Page);
    settle(&mut app);
    assert_eq!(app.tabs.active(), Some(first));
    assert_eq!(app.tabs.current().unwrap().current().scroll, saved);
}

#[test]
fn reader_links_open_the_expected_page_and_back_restores_reader() {
    let mut app = start();
    visit(&mut app, "violethue://coast");
    settle(&mut app);
    app.act(A::Reader);
    app.update(app.now + 1);
    let id = app.tabs.active().unwrap();
    app.engine.send(id, Request::Scroll(0, 0, 0, 380));
    app.update(app.now + 1);
    let offset = app.tabs.current().unwrap().current().reader_scroll;
    assert_eq!(offset, Some(380));
    // Locate the first inline link by its violet underline, independent of
    // font metrics. The page contains no controls in this region.
    let mut ui = Renderer::default();
    let mut c = Canvas::new(W as usize, H as usize);
    ui.draw(&mut app, &mut c);
    let accent = app.prefs.reading.theme.palette().accent;
    let (x, y) = (140..1340)
        .find_map(|y| {
            (46..644)
                .find(|&x| (0..24).all(|i| c.get(x + i, y) == accent))
                .map(|x| (x + 12, y - 10))
        })
        .expect("inline link");
    app.engine
        .send(id, Request::Tap(x, y - violethue::browser::TOP));
    settle(&mut app);
    assert_eq!(app.tabs.current().unwrap().url(), "violethue://guide");
    app.act(A::Back);
    settle(&mut app);
    app.update(app.now + 1);
    let tab = app.tabs.current().unwrap();
    assert_eq!(tab.url(), "violethue://coast");
    assert_eq!(tab.current().reader_scroll, offset);
}

#[test]
fn reader_presets_reflow_locally_and_restore_the_exact_web_page() {
    use violethue::reading::{Reading, Size, Spacing, Theme, Typeface};
    let mut app = start();
    visit(&mut app, "violethue://coast");
    settle(&mut app);
    let id = app.tabs.active().unwrap();
    let mut renderer = Renderer::default();
    let mut c = Canvas::new(W as usize, H as usize);
    renderer.draw(&mut app, &mut c);
    let original = c.px.to_vec();
    app.act(A::Reader);
    app.update(app.now + 1);
    renderer.draw(&mut app, &mut c);
    let serif = c.px.to_vec();
    assert_eq!(app.hits.at(166, 1512), A::Appearance);
    // In-place recoloring must match a freshly opened Reader pixel for pixel.
    app.act(A::Appearance);
    app.act(A::SetReading(Reading {
        theme: Theme::Ink,
        ..Reading::default()
    }));
    app.act(A::Dismiss);
    app.update(app.now + 1);
    renderer.draw(&mut app, &mut c);
    let ink = c.px.to_vec();
    for _ in 0..2 {
        app.act(A::Reader);
        app.update(app.now + 1);
    }
    renderer.draw(&mut app, &mut c);
    assert!(c.px[..] == ink);
    app.act(A::Appearance);
    app.update(app.now + 350);
    renderer.draw(&mut app, &mut c);
    assert_eq!(
        app.hits.at(603, 1045),
        A::SetReading(Reading {
            theme: Theme::Ink,
            ..Reading::default()
        })
    );
    for face in [Typeface::Go, Typeface::Inter] {
        app.act(A::SetReading(Reading {
            face,
            ..Reading::default()
        }));
        app.update(app.now + 1);
        renderer.draw(&mut app, &mut c);
        assert_ne!(&c.px[..720 * 750], &serif[..720 * 750]);
    }
    let choice = Reading {
        face: Typeface::Serif,
        theme: Theme::Ink,
        size: Size::Large,
        spacing: Spacing::Airy,
    };
    app.act(A::SetReading(choice));
    app.update(app.now + 1);
    renderer.draw(&mut app, &mut c);
    assert_eq!(c.get(30, 96), 0xff1a1921);
    assert_eq!(Profile::parse(&app.prefs.encode()).reading, choice);
    assert!(app.save && !app.engine.has_work());
    assert_eq!(app.tabs.active(), Some(id));
    app.act(A::SetReading(Reading::default()));
    app.act(A::Dismiss);
    app.update(app.now + 1);
    renderer.draw(&mut app, &mut c);
    assert!(c.px[..] == serif);
    app.act(A::Reader);
    app.update(app.now + 1);
    renderer.draw(&mut app, &mut c);
    assert!(c.px[..] == original);
}

#[test]
fn reader_keeps_both_offsets_across_navigation_and_sleep() {
    use violethue::browser::TAB_SLEEP_MS;
    let mut app = start();
    visit(&mut app, "violethue://coast");
    settle(&mut app);
    let id = app.tabs.active().unwrap();
    assert!(app.engine.reader_available(id));
    app.engine.send(id, Request::Scroll(100, 400, 0, 340));
    app.update(app.now + 1);
    assert_eq!(app.tabs.current().unwrap().current().scroll, 340);
    app.act(A::Menu);
    app.act(A::Reader);
    app.update(app.now + 1);
    assert_eq!(app.panel, Panel::Page);
    let mut ui = Renderer::default();
    let mut canvas = Canvas::new(W as usize, H as usize);
    ui.draw(&mut app, &mut canvas);
    assert_eq!(canvas.get(30, 96), 0xfff8f6ef);
    app.engine.send(id, Request::Scroll(100, 400, 0, 151));
    app.update(app.now + 1);
    let offsets = |a: &App| {
        let entry = a.tabs.by_id(id).unwrap().current();
        (entry.scroll, entry.reader_scroll)
    };
    assert_eq!(offsets(&app), (340, Some(151)));
    visit(&mut app, "violethue://night");
    settle(&mut app);
    assert_eq!(offsets(&app), (0, None));
    app.act(A::Back);
    settle(&mut app);
    app.update(app.now + 1);
    assert_eq!(offsets(&app), (340, Some(151)));
    app.act(A::New);
    visit(&mut app, "violethue://tides");
    settle(&mut app);
    app.update(app.now + TAB_SLEEP_MS + 1);
    assert_eq!(app.tabs.by_id(id).unwrap().status, Status::Paused);
    app.act(A::Pick(id));
    settle(&mut app);
    app.update(app.now + 1);
    assert_eq!(offsets(&app), (340, Some(151)));
    ui.draw(&mut app, &mut canvas);
    assert_eq!(canvas.get(30, 96), 0xfff8f6ef);
    app.act(A::Reader);
    app.update(app.now + 1);
    assert_eq!(offsets(&app), (340, None));
    ui.draw(&mut app, &mut canvas);
    assert_eq!(canvas.get(30, 96), 0xffffffff);
}
