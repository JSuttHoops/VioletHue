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
        r.app.act(Action::Menu);
        r.app.act(Action::ToggleEngine);
        assert!(r.tab().script);
        r.wait("menu opens a LibWeb tab", |r| {
            !r.app.busy() && r.color(20, 130) == 0xfaf8f1
        });
        r.app.act(Action::Edit);
        r.text("violethue://check");
        r.app.key(Key::Enter);
        let (name, color) = ("LibWeb first frame", 0xf6f4fc);
        r.wait(name, |r| !r.app.busy() && r.color(20, 130) == color);
        r.tap(146, 416, 100);
        r.wait(
            "LibJS click changes both the title and painted style",
            |r| r.tab().label() == "Violet 1" && r.color(20, 130) == 0xdecaff,
        );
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
        r.app.act(Action::Menu);
        r.app.act(Action::ToggleEngine);
        r.wait("return to lightweight browsing", |r| {
            !r.app.busy() && !r.tab().script
        });
    }
}
