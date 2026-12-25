//! Only this module reads the Violet input queue and presents the screen.
mod input;
mod metrics;
use engine::violet::{self, PinchEvent, device::*};
use std::time::Instant;
use violethue::{
    browser::Browser,
    edit::Key,
    library::Library,
    ui::Renderer,
    web::{Backend, Engine},
};

// VioletOS reserves a small shared set of 16 × 16, single-color Home icons.
// Only set or update the bundled design on request. Keep the owner's drawing.
fn install_flower() -> &'static str {
    use violet::look;
    const ID: &str = "violethue";
    const OUTLINE: [u16; 16] = [
        0b0001_1110_0111_1000,
        0b0011_0011_1100_1100,
        0b0010_0001_1000_0100,
        0b0011_0000_0000_1100,
        0b0111_0011_1100_1110,
        0b1100_0110_0110_0011,
        0b1000_1010_0101_0001,
        0b1000_1111_1111_0001,
        0b1000_1010_0101_0001,
        0b1100_0110_0110_0011,
        0b0111_0011_1100_1110,
        0b0001_1000_0001_1000,
        0b0000_1000_0001_0000,
        0b0000_1100_0011_0000,
        0b0000_0111_1110_0000,
        0b0000_0000_0000_0000,
    ];
    const FLOWER: [u16; 16] = [
        0b0001_1100_0011_1000,
        0b0011_1110_0111_1100,
        0b0011_1110_0111_1100,
        0b0011_1100_0011_1100,
        0b0001_0011_1100_1000,
        0b0110_0110_0110_0110,
        0b1110_1010_0101_0111,
        0b1110_1111_1111_0111,
        0b1110_1010_0101_0111,
        0b0110_0110_0110_0110,
        0b0111_0011_1100_1110,
        0b0011_0000_0000_1100,
        0b0000_0111_1110_0000,
        0b0000_1111_1111_0000,
        0b0000_0111_1110_0000,
        0b0000_0011_1100_0000,
    ];
    look::refresh();
    match look::look().own_icon(ID) {
        Some(&FLOWER) => "Flower already on Home",
        Some(icon) if icon != &OUTLINE => "Custom icon kept",
        _ if !look::set_own_icon(ID, Some(FLOWER)) => "No free Home icon slots",
        _ if look::look().own_icon(ID) == Some(&FLOWER) => "Flower added to Home",
        _ => "Couldn’t save Home icon",
    }
}

fn key(code: u16) -> Option<Key> {
    Some(match code {
        KEY_BACKSPACE => Key::Delete,
        KEY_ENTER => Key::Enter,
        0x129 => Key::Escape,
        0x12b => Key::Tab,
        0x14f => Key::Right,
        0x150 => Key::Left,
        0x151 => Key::Down,
        0x152 => Key::Up,
        _ => return None,
    })
}
pub fn run() -> std::io::Result<()> {
    #[cfg(feature = "full")]
    // SAFETY: no input, renderer or fetch workers started yet.
    unsafe {
        violethue::web::prepare_profile()
    };
    let engine = Backend::new();
    let mut screen = Screen::open()?;
    let mut canvas = screen.canvas();
    let mut input = input::Input::open()?;
    let mut app = match Library::open("/data/violethue") {
        Ok(library) => Browser::with_library(engine, library),
        Err(_) => {
            let mut app = Browser::new(engine, Default::default());
            app.alert("Storage unavailable · Browse only");
            app
        }
    };
    let mut painter = Renderer::default();
    let mut samples = metrics::Samples::new();
    let mut pinch = Pinch::new();
    if Backend::CAN_ZOOM {
        violet::enable_multitouch();
    }
    // Cold font and keyboard rendering can consume most of a short animation.
    // Start the UI clock only once the user can see the first frame.
    let clock = std::cell::OnceCell::<Instant>::new();
    let elapsed = || {
        clock
            .get()
            .map_or(0, |start| start.elapsed().as_millis() as u64)
    };
    violet::log("VioletHue ready");
    let mut running = true;
    while running {
        app.update(elapsed());
        painter.expire_previews(app.now);
        if std::mem::take(&mut app.save) {
            app.alert("Storage unavailable · Not saved");
        }
        if std::mem::take(&mut app.install_flower) && app.focused {
            app.alert(install_flower());
        }
        if std::mem::take(&mut app.home) {
            app.focus_changed(false);
            painter.clear();
            violet::home();
        }
        if app.dirty && app.focused {
            let damage = painter.draw(&mut app, &mut canvas);
            screen.show(&canvas, damage);
            clock.get_or_init(Instant::now);
            samples.presented(&app);
            app.engine.preload();
        }
        samples.observe(&app);
        for e in input.events(app.delay())? {
            app.now = elapsed();
            let stamp = if e.t_us == 0 { app.now } else { e.t_us / 1000 };
            match e.kind {
                LIFECYCLE => match e.value {
                    FOCUS_GAINED => {
                        // Measure the remaining pool before restoring the selected page.
                        samples.background(&app);
                        app.focus_changed(true);
                    }
                    FOCUS_LOST => {
                        // Trusted UI also emits FOCUS_LOST while this app is
                        // still in front, e.g. the first network permission.
                        let covered = app.busy()
                            && violet::sys("status")
                                .split_ascii_whitespace()
                                .any(|item| item == "focused=1");
                        app.focus_lost(covered);
                        painter.clear();
                        pinch.reset();
                    }
                    QUIT => {
                        running = false;
                        break;
                    }
                    LOW_MEMORY => {
                        app.low_memory();
                        painter.clear();
                    }
                    _ => {}
                },
                _ if !app.focused => {}
                MT_DOWN | MT_MOVE | MT_UP => match pinch.feed(&e) {
                    Some(PinchEvent::Start { cx, cy, .. }) => app.pinch(cx as i32, cy as i32, 0.),
                    Some(PinchEvent::Move { cx, cy, scale, .. }) => {
                        app.pinch(cx as i32, cy as i32, scale as f64 - 1.)
                    }
                    _ => {}
                },
                TOUCH_DOWN if !pinch.active() => app.down(e.x, e.y, stamp),
                TOUCH_MOVE if !pinch.active() => app.drag(e.x, e.y, stamp),
                TOUCH_UP => app.up(e.x, e.y, stamp),
                TEXT => {
                    if let Some(ch) = char::from_u32(e.value as u32) {
                        match ch {
                            '\n' | '\r' => app.key(Key::Enter),
                            '\x08' => app.key(Key::Delete),
                            ch if !ch.is_control() => app.key(Key::Char(ch)),
                            _ => {}
                        }
                    }
                }
                KEY_DOWN => {
                    if let Some(k) = key(e.code) {
                        app.key(k);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}
