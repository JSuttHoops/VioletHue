#[cfg(not(violet_guest))]
fn main() {
    eprintln!("Use tools/build-full.ps1 -Step Package with a packaged engine.");
    std::process::exit(2);
}

#[cfg(violet_guest)]
fn main() {
    device::test();
}

#[cfg(violet_guest)]
mod device {
    use engine::violet::Canvas;
    use std::time::{Duration, Instant};
    use violethue::{
        browser::{Action, Browser, H, W},
        edit::Key,
        profile::Profile,
        tabs::{Status, Tab},
        ui::Renderer,
        web::{Backend, Engine},
    };

    struct Run {
        app: Browser<Backend>,
        ui: Renderer,
        frame: Canvas,
        clock: Instant,
    }

    impl Run {
        fn tab(&self) -> &Tab {
            self.app.tabs.current().expect("expected an active tab")
        }
        fn color(&self, x: usize, y: usize) -> u32 {
            self.frame.px[y * W as usize + x] & 0xffffff
        }
        fn tick(&mut self) {
            self.app.update(self.clock.elapsed().as_millis() as u64);
            if self.app.dirty {
                self.ui.draw(&mut self.app, &mut self.frame);
            }
        }
        fn wait(&mut self, name: &str, check: impl Fn(&Self) -> bool) {
            let start = Instant::now();
            loop {
                self.tick();
                let status = self.tab().status;
                assert!(!matches!(status, Status::Failed(_)), "{name}: {status:?}");
                if check(self) {
                    println!("PASS  {name} {:?}", self.clock.elapsed());
                    break;
                }
                assert!(
                    start.elapsed().as_secs() < 240,
                    "{name} timed out at {:?} {status:?} on {}",
                    self.app.panel,
                    self.tab().url()
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        fn text(&mut self, s: &str) {
            for ch in s.chars() {
                self.app.key(Key::Char(ch));
            }
        }
        fn tap(&mut self, x: i32, y: i32, ms: u64) {
            let t = self.app.now;
            self.app.down(x, y, t);
            self.app.up(x, y, t + ms);
        }
    }
    pub fn test() {
        unsafe { violethue::web::prepare_profile() };
        let mut r = Run {
            app: Browser::new(Backend::new(), Profile::default()),
            ui: Renderer::default(),
            frame: Canvas::new(W as usize, H as usize),
            clock: Instant::now(),
        };
        r.tick();
        println!("first frame {:?}", r.clock.elapsed());
        r.app.engine.preload();
        r.app.engine.preload();
        r.text("violethue://guide");
        r.app.key(Key::Enter);
        r.wait("lightweight page", |r| !r.app.busy() && !r.tab().script);
        println!("preload state {:?}", r.app.engine.scripts());
        let id = r.tab().id;
        r.wait("background engine ready", |r| {
            r.app.engine.scripts() == violethue::web::ScriptState::Ready
        });
        assert!(!r.tab().script);
        r.app.act(Action::Edit);
        r.text("violethue://check");
        r.app.key(Key::Enter);
        let (name, color) = ("LibWeb first frame", 0xf6f4fc);
        r.wait(name, |r| !r.app.busy() && r.color(20, 130) == color);
        assert!(r.tab().script);
        assert_eq!(r.tab().id, id);
        assert_eq!(r.app.tabs.all.len(), 1);
        r.tap(146, 416, 100);
        r.wait(
            "LibJS click changes both the title and painted style",
            |r| r.tab().label() == "Violet 1" && r.color(20, 130) == 0xdecaff,
        );
        assert!(r.tab().script);
        assert_eq!(r.tab().id, id);
        assert_eq!(r.app.tabs.all.len(), 1);
        r.tap(146, 416, 100);
        r.wait("second click preserves JavaScript state", |r| {
            r.tab().label() == "Violet 2" && r.color(20, 130) == 0xf6f4fc
        });
        let field_top = (600..1240)
            .find(|y| r.color(110, *y) == 0xbcb2e2)
            .expect("script did not insert a text box");
        r.tap(180, field_top as i32 + 44, 100);
        r.wait("web form requests the native keyboard", |r| r.app.keyboard);
        r.text("violet");
        r.wait("web input event", |r| {
            r.color(80, field_top + 20) == 0xebe4ff
        });
        r.app.key(Key::Enter);
        r.wait("web form submits and releases keyboard focus", |r| {
            !r.app.keyboard && r.color(80, field_top + 20) == 0xd7f5e4
        });
        r.app.act(Action::Back);
        r.wait("native history restores the guide", |r| {
            !r.app.busy() && r.tab().url() == "violethue://guide"
        });
        assert!(!r.tab().script);
        assert_eq!(r.tab().id, id);

        // Exercise a real HTTP response, external script and fetch in
        // Docker's isolated network. No DNS or public service is needed.
        let origin = fixture();
        r.app.act(Action::Edit);
        r.text(&format!("{origin}/plain"));
        r.app.key(Key::Enter);
        r.wait("HTTP page with only JSON stays lightweight", |r| {
            !r.tab().script && !r.app.busy() && r.tab().label() == "Reading"
        });
        r.app.act(Action::Edit);
        r.text(&format!("{origin}/interactive"));
        r.app.key(Key::Enter);
        r.wait("automatic HTTP handoff, external script and fetch", |r| {
            r.tab().script && r.tab().label() == "Fetched data"
        });
        assert_eq!(r.tab().id, id);
        assert_eq!(r.app.tabs.all.len(), 1);
    }

    fn fixture() -> String {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut stream = BufReader::new(socket);
                    let mut request = String::new();
                    if stream.read_line(&mut request).is_err() {
                        return;
                    }
                    let mut line = String::new();
                    loop {
                        line.clear();
                        if !matches!(stream.read_line(&mut line), Ok(n) if n>0)
                            || line.trim().is_empty()
                        {
                            break;
                        }
                    }
                    let (mime, body) = match request.split_whitespace().nth(1) {
                        Some("/plain") => (
                            "text/html",
                            "<title>Reading</title><script type=application/json>{}</script><p>News</p>",
                        ),
                        Some("/interactive") => (
                            "text/html",
                            "<title>Loading data</title><script defer src=/app.js></script><p>Fetching</p>",
                        ),
                        Some("/app.js") => (
                            "text/javascript",
                            "fetch('/value').then(r=>r.text()).then(t=>document.title=t)",
                        ),
                        Some("/value") => ("text/plain", "Fetched data"),
                        _ => ("text/plain", ""),
                    };
                    let _ = write!(
                        stream.get_mut(),
                        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                });
            }
        });
        origin
    }
}
