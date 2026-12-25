use super::*;
use engine::video::{blit_landscape, blit_portrait};

fn clock(ms: u32) -> String {
    let seconds = ms / 1000;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

impl Ui<'_> {
    pub(super) fn player(&mut self, player: &crate::media::Player) {
        let s = &player.state;
        self.c.fill(R(0, 0, W, H), 0xff100f15);
        if let Some(frame) = &s.frame {
            if player.landscape {
                blit_landscape(self.c, frame, R(0, TOP, W, H));
                return;
            }
            blit_portrait(self.c, frame, R(0, 256, W, 900));
            self.icon(Icon::ZoomIn, 646, 158, 44, LILAC);
        }
        self.icon(Icon::Close, 74, 158, 44, WHITE);
        self.mid(&s.title, 360, 158, 458, medium(31, WHITE));
        if let Some(error) = &s.error {
            self.mid("Can’t play this video", 360, 540, 660, medium(41, WHITE));
            let reason = if error.contains("Sign in") {
                "YouTube requires sign-in for this video."
            } else {
                error
            };
            self.mid(reason, 360, 616, 660, regular(26, LILAC));
        } else if s.frame.is_none() {
            self.mid(&s.status, 360, 580, 650, medium(32, LILAC));
        }
        if s.error.is_some() {
            self.c.circle(360., 1295., 77., 0xffc8afff);
            self.icon(Icon::Reload, 360, 1295, 55, INK);
            self.mid("Try again", 360, 1430, 520, medium(27, LILAC));
            return;
        }
        if !s.quality.is_empty() {
            self.mid(&s.quality, 360, 961, 620, regular(25, LILAC));
        }
        let pos = player.scrub.unwrap_or(s.position_ms);
        let edge = |ms: u32| {
            48 + (624 * ms.min(s.duration_ms) as u64 / s.duration_ms.max(1) as u64) as i32
        };
        for (end, ink) in [
            (672, 0xff36333f),
            (edge(s.buffered_ms), 0xff696477),
            (edge(pos), 0xffbb9cff),
        ] {
            if end > 48 {
                self.c.round_rect(R(48, 1060, end, 1070), 5., ink);
            }
        }
        if s.duration_ms > 0 {
            self.c.circle(
                edge(pos) as f32,
                1065.,
                if player.scrub.is_some() { 20. } else { 13. },
                WHITE,
            );
        }
        self.mid(&clock(pos), 116, 1121, 170, regular(26, WHITE));
        self.mid(&clock(s.duration_ms), 604, 1121, 170, regular(26, FAINT));
        let restart = s.ended;
        if !restart && s.duration_ms > 0 {
            self.mid("−10 s", 151, 1295, 155, medium(32, WHITE));
            self.mid("+10 s", 569, 1295, 155, medium(32, WHITE));
        }
        self.c.circle(360., 1295., 77., 0xffc8afff);
        if restart {
            self.icon(Icon::Reload, 360, 1295, 55, INK);
        } else if s.paused {
            for i in 0..44 {
                let h = 29. - i as f32 * 0.65;
                self.c.line(
                    344. + i as f32,
                    1295. - h,
                    344. + i as f32,
                    1295. + h,
                    2.5,
                    INK,
                );
            }
        } else {
            self.icon(Icon::Pause, 360, 1295, 60, INK);
        }
        if restart {
            self.mid("Replay", 360, 1430, 520, medium(27, LILAC));
        }
    }
}
