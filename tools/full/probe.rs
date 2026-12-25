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
        library::Library,
        tabs::{Status, Tab},
        ui::Renderer,
        web::{Backend, Engine},
    };

    use std::sync::atomic::{AtomicUsize, Ordering};
    static ADS: AtomicUsize = AtomicUsize::new(0);
    static CONTROLS: AtomicUsize = AtomicUsize::new(0);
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
                assert!(
                    !matches!(
                        self.app.engine.scripts(),
                        violethue::web::ScriptState::Failed(_)
                    ),
                    "engine failed {:?}",
                    self.app.engine.scripts()
                );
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
            app: Browser::with_library(Backend::new(), Library::open("/tmp/hue-probe").unwrap()),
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
        r.app.act(Action::Edit);
        r.text(&format!("{origin}/phone"));
        r.app.key(Key::Enter);
        r.wait("mobile viewport and responsive thread", |r| {
            let label = r.tab().label();
            assert!(!label.starts_with("Mismatch"), "{label}");
            r.tab().script && label == "Mobile thread"
        });
        r.app.act(Action::Edit);
        r.text(&format!("{origin}/news"));
        r.app.key(Key::Enter);
        r.wait("script request filters and first-party control", |r| {
            assert_ne!(r.tab().label(), "Allowed");
            r.tab().script && !r.app.busy() && r.tab().label() == "Protected"
        });
        assert_eq!(ADS.load(Ordering::Relaxed), 0);
        assert!(CONTROLS.load(Ordering::Relaxed) > 0);
        assert!(r.app.engine.blocked_count() > 0);
        r.app.act(Action::Menu);
        r.wait("Reader detects a JavaScript-generated article", |r| {
            r.app.engine.reader_available(id)
        });
        r.app.act(Action::Reader);
        r.wait("Reader on the same tab", |r| {
            r.tab().current().reader_scroll.is_some()
        });
        r.app.act(Action::Save);
        assert!(r.app.can_download());
        r.app.act(Action::ToggleDownload);
        r.app.act(Action::ConfirmPin);
        let library = Library::open("/tmp/hue-probe").unwrap();
        let pin = &library.profile().pins[0];
        let saved = library.article(pin.offline.unwrap(), &pin.url).unwrap();
        assert!(
            saved.contains("island") && !saved.contains("Cash prize") && !saved.contains("<img")
        );
        assert_eq!(ADS.load(Ordering::Relaxed), 0);
        println!("PASS  offline article excludes ad slots and remote pictures");
        r.app.act(Action::Reader);
        r.wait("return from Reader to protected JS page", |r| {
            r.tab().script
                && !r.app.busy()
                && r.tab().label() == "Protected"
                && r.tab().current().reader_scroll.is_none()
        });
        r.app.act(Action::Shield);
        r.app.act(Action::ToggleSite("127.0.0.1".into()));
        assert_eq!(
            Library::open("/tmp/hue-probe")
                .unwrap()
                .profile()
                .allowed_sites,
            ["127.0.0.1"]
        );
        r.app.act(Action::Reload);
        r.wait("site exception allows scripts after reload", |r| {
            !r.app.busy() && r.tab().label() == "Allowed"
        });
        assert!(ADS.load(Ordering::Relaxed) >= 2);
        r.app.act(Action::Shield);
        r.app.act(Action::ToggleSite("127.0.0.1".into()));
        assert!(
            Library::open("/tmp/hue-probe")
                .unwrap()
                .profile()
                .allowed_sites
                .is_empty()
        );
        let before = ADS.load(Ordering::Relaxed);
        r.app.act(Action::Reload);
        r.wait("site blocking restored", |r| {
            !r.app.busy() && r.tab().label() == "Protected"
        });
        assert_eq!(ADS.load(Ordering::Relaxed), before);
        r.app.act(Action::ToggleEngine);
        r.wait("explicit lightweight mode", |r| {
            !r.tab().script && !r.app.busy() && r.tab().lightweight
        });
        assert_eq!(ADS.load(Ordering::Relaxed), before);
        r.app.act(Action::ToggleEngine);
        r.wait("automatic mode restores scripts with blocking", |r| {
            r.tab().script && !r.app.busy() && r.tab().label() == "Protected"
        });
        assert_eq!(ADS.load(Ordering::Relaxed), before);
        r.app.act(Action::Edit);
        r.text(&format!("{origin}/media"));
        r.app.key(Key::Enter);
        r.wait("large media response reaches the decoder", |r| {
            assert_ne!(r.tab().label(), "Media error");
            r.tab().script && r.tab().label() == "Playable WAV"
        });
        r.tap(240, 220, 80);
        r.wait("playback clock advances across pause and seek", |r| {
            assert_ne!(r.tab().label(), "Media error");
            r.tab().label() == "Playback finished"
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
                    let path = request.split_whitespace().nth(1);
                    if path == Some("/silence.wav") {
                        // Two seconds of mono PCM in one response, well over
                        // LibIPC's 64 KiB inline limit. No speakers required.
                        let size = 2 * 48000 * 2u32;
                        let mut response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            size + 44
                        ).into_bytes();
                        response.extend(b"RIFF");
                        response.extend((size + 36).to_le_bytes());
                        response.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
                        response.extend(48000u32.to_le_bytes());
                        response.extend(96000u32.to_le_bytes());
                        response.extend(b"\x02\0\x10\0data");
                        response.extend(size.to_le_bytes());
                        response.resize(response.len() + size as usize, 0);
                        let _ = stream.get_mut().write_all(&response);
                        return;
                    }
                    if path == Some("/ads/photo.jpg") {
                        ADS.fetch_add(1, Ordering::Relaxed);
                        let _ = stream
                            .get_mut()
                            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let (mime, body) = match path {
                        Some("/news") => (
                            "text/html",
                            r#"<body><article><h1>The island garden</h1>
                        <div class="ad-slot">Cash prize</div><img src="/ads/photo.jpg" alt="sponsor"></article>
                        <script>
                        const story=document.querySelector("article");
                        for(let i=0;i<8;i++){
                            let p=document.createElement('p');
                            p.textContent="The island garden was planted over many years, in the shelter of the old stone wall. In spring the path winds through wild flowers and opens onto the sea.";
                            story.appendChild(p);
                        }
                        Promise.all(["/ads/banner.js","/tracking/pixel.gif","/control"].map(path=>fetch(path).then(r=>r.ok,()=>false)))
                          .then(([ad,tracker,ok])=>document.title=!ok?"Error":ad&&tracker?"Allowed":!ad&&!tracker?"Protected":"Partial");
                        </script></body>"#,
                        ),
                        Some("/ads/banner.js" | "/tracking/pixel.gif") => {
                            ADS.fetch_add(1, Ordering::Relaxed);
                            ("text/plain", "ad")
                        }
                        Some("/control") => {
                            CONTROLS.fetch_add(1, Ordering::Relaxed);
                            ("text/plain", "ok")
                        }
                        Some("/media") => (
                            "text/html",
                            r#"<audio id="clip" preload="auto" src="/silence.wav"></audio>
                            <button style="width:90vw;height:200px">Play silence</button>
                            <script>
                            const clip = document.getElementById("clip");
                            let resumed = false;
                            const fail = () => document.title = "Media error";
                            clip.onerror = fail;
                            clip.oncanplay = () => {
                                if (!resumed) document.title = clip.duration===2 ? "Playable WAV" : "Media error";
                            };
                            document.querySelector("button").onclick = () => clip.play().catch(fail);
                            clip.ontimeupdate = () => {
                                if (resumed || clip.paused || clip.currentTime < 0.25) return;
                                resumed = true;
                                // Sites probe graphics features during playback. The clock
                                // must recover even when the platform has no WebGL driver.
                                document.createElement("canvas").getContext("webgl");
                                clip.pause();
                                clip.onseeked = () => clip.play().catch(fail);
                                clip.currentTime = 1;
                            };
                            clip.onended = () => {
                                document.title = resumed && clip.currentTime>=1.95 ? "Playback finished" : "Media error";
                            };
                            </script>"#,
                        ),
                        Some("/phone") => (
                            "text/html",
                            r#"<meta name="viewport" content="width=device-width,initial-scale=1">
                            <style>body{margin:0}article{width:640px}
                            @media(max-width:480px) and (orientation:portrait){
                            article{width:100%;display:flex} p{min-width:0;overflow-wrap:anywhere}}</style>
                            <article><b>A</b><p>longUninterruptedThreadReplyThatWouldOverflowANarrowMobileScreen</p></article>
                            <script>
                            const metrics = [screen.width,screen.height,innerWidth,devicePixelRatio];
                            document.title = screen.width===360 && screen.height===800 && innerWidth===360
                              && navigator.userAgent.includes("Mobile") && document.documentElement.scrollWidth<=innerWidth
                              ? "Mobile thread" : "Mismatch " + metrics.join(",");
                            </script>"#,
                        ),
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
