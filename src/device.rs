//! Only this module reads the Violet input queue and presents the screen.
mod input;
mod metrics;
use engine::violet::{self, PinchEvent, device::*, store::Journal};
use std::time::Instant;
use violethue::{
    browser::Browser,
    edit::Key,
    profile::Profile,
    ui::Renderer,
    web::{Backend, Engine},
};

// VioletOS reserves a small shared set of 16 × 16, single-color Home icons.
// Only claim an empty slot on request. Preserve any design the owner drew.
fn install_flower() -> &'static str {
    use violet::look;
    const ID: &str = "violethue";
    const FLOWER: [u16; 16] = [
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
    look::refresh();
    match look::look().own_icon(ID) {
        Some(&FLOWER) => "Flower already on Home",
        Some(_) => "Custom icon kept",
        None if !look::set_own_icon(ID, Some(FLOWER)) => "No free Home icon slots",
        None if look::look().own_icon(ID) == Some(&FLOWER) => "Flower added to Home",
        None => "Couldn’t save Home icon",
    }
}

fn load_profile() -> (Profile, Journal) {
    let _ = std::fs::create_dir_all("/data/violethue");
    let mut journal = Journal::new("violethue/prefs");
    let prefs = Profile::parse(&journal.load_str(""));
    (prefs, journal)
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
    let engine = Backend::new();
    let (prefs, mut journal) = load_profile();
    let mut screen = Screen::open()?;
    let mut canvas = screen.canvas();
    let mut input = input::Input::open()?;
    let mut app = Browser::new(engine, prefs);
    let mut painter = Renderer::default();
    let mut samples = metrics::Samples::new();
    let mut pinch = Pinch::new();
    if Backend::CAN_ZOOM {
        violet::enable_multitouch();
    }
    let clock = Instant::now();
    let elapsed = || clock.elapsed().as_millis() as u64;
    violet::log("VioletHue ready");
    let mut running = true;
    while running {
        app.update(elapsed());
        painter.expire_previews(app.now);
        if std::mem::take(&mut app.save) {
            let raw = app.prefs.encode();
            journal.save_str(&raw);
            if journal.load_str("") != raw {
                app.alert("Couldn’t write preferences");
            }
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
            samples.presented(&app);
        }
        samples.observe(&app);
        for e in input.events(app.delay())? {
            app.now = elapsed();
            let stamp = if e.t_us == 0 { app.now } else { e.t_us / 1000 };
            match e.kind {
                LIFECYCLE => match e.value {
                    FOCUS_GAINED => app.focus_changed(true),
                    FOCUS_LOST => {
                        app.focus_changed(false);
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
