//! One foreground, user-initiated player. No decoder is retained by a tab.
use crate::edit::Key;
use engine::{
    dom,
    shield::Protection,
    url::Url,
    video::{PlayerSnapshot, VideoPlayer, VideoSource},
};

fn mp4(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("m4v"))
}

fn source(address: &str) -> Option<VideoSource> {
    let url = Url::parse(address)?;
    let parsed = url::Url::parse(address).ok()?;
    if url.is_private_or_local_host()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    if mp4(parsed.path()) {
        let title = parsed.path_segments()?.next_back()?.to_owned();
        return Some(VideoSource::DirectMp4 { url, title });
    }
    if url.https
        && matches!(
            url.authority.as_str(),
            "www.youtube.com" | "m.youtube.com" | "youtube.com"
        )
        && parsed.path() == "/watch"
        && parsed
            .query_pairs()
            .any(|(k, v)| k == "lb_play" && v == "1")
    {
        let (_, id) = parsed.query_pairs().find(|(k, _)| k == "v")?;
        if id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Some(VideoSource::YouTube {
                id: id.into_owned(),
                title: "YouTube".into(),
                author: String::new(),
            });
        }
    }
    None
}

pub(crate) fn links(doc: &mut dom::Document, base: &Url, policy: Protection) {
    use engine::net::ResourceKind;
    let mut count = 0;
    for id in 1..=doc.nodes.len() {
        if doc.name(id) != "video" || doc.attribute(id, "hidden").is_some() {
            continue;
        }
        let candidate = std::iter::once(id)
            .chain(
                doc.nodes[id - 1]
                    .children
                    .iter()
                    .copied()
                    .filter(|&i| doc.name(i) == "source"),
            )
            .filter_map(|i| base.join(doc.attribute(i, "src")?))
            .find(|u| {
                (!base.https || u.https)
                    && source(&u.document()).is_some()
                    && !policy.skip_resource(u, ResourceKind::Image)
            });
        if let Some(url) = candidate {
            doc.play_link(id, url.document());
            count += 1;
            if count >= 32 {
                break;
            }
        }
    }
}

pub(crate) struct Player {
    driver: VideoPlayer,
    source: VideoSource,
    policy: Protection,
    pub state: PlayerSnapshot,
    pub landscape: bool,
    pub scrub: Option<u32>,
    touch: Option<(i32, i32)>,
}

fn time_at(x: i32, total: u32) -> u32 {
    ((x - 48).clamp(0, 624) as u64 * total as u64 / 624) as u32
}
impl Player {
    pub fn open(url: &str, policy: Protection) -> Option<Self> {
        let source = source(url)?;
        let driver = VideoPlayer::start(source.clone(), policy);
        Some(Self {
            state: driver.snapshot(),
            driver,
            source,
            policy,
            landscape: false,
            scrub: None,
            touch: None,
        })
    }
    pub fn update(&mut self) -> bool {
        let s = self.driver.snapshot();
        let old = &self.state;
        let changed = s.frame_seq != old.frame_seq
            || s.paused != old.paused
            || s.ended != old.ended
            || s.status != old.status
            || s.error != old.error
            || s.position_ms / 200 != old.position_ms / 200
            || s.duration_ms != old.duration_ms;
        if s.error.is_some() || s.ended {
            self.landscape = false;
        }
        self.state = s;
        changed
    }
    pub fn delay(&self) -> u64 {
        if self.state.error.is_some() || self.state.paused || self.state.ended {
            350
        } else if self.state.frame.is_none() {
            100
        } else {
            33
        }
    }
    fn play(&mut self) {
        if self.state.error.is_some() || (self.state.ended && self.state.duration_ms == 0) {
            self.driver.stop();
            self.driver = VideoPlayer::start(self.source.clone(), self.policy);
        } else {
            // At EOF Ladybird rewinds the existing decoder and range cache.
            self.driver.toggle_pause();
        }
        self.update();
    }
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Escape if self.landscape => self.landscape = false,
            Key::Escape => return true,
            Key::Enter | Key::Char(' ') => self.play(),
            Key::Left => self.driver.seek_rel_ms(-10000),
            Key::Right => self.driver.seek_rel_ms(10000),
            _ => {}
        }
        false
    }
    pub fn down(&mut self, x: i32, y: i32) {
        self.touch = Some((x, y));
        if !self.landscape && (1000..=1130).contains(&y) && self.state.duration_ms > 0 {
            self.scrub = Some(time_at(x, self.state.duration_ms));
        }
    }
    pub fn drag(&mut self, x: i32) {
        if self.scrub.is_some() {
            self.scrub = Some(time_at(x, self.state.duration_ms));
        }
    }
    pub fn up(&mut self, x: i32, y: i32) -> bool {
        let Some((sx, sy)) = self.touch.take() else {
            return false;
        };
        if let Some(last) = self.scrub.take() {
            let target = if (x, y) == (0, 0) {
                last
            } else {
                time_at(x, self.state.duration_ms)
            };
            self.driver.seek_ms(target);
            return false;
        }
        let (x, y) = if (x, y) == (0, 0) { (sx, sy) } else { (x, y) };
        if (x - sx).abs().max((y - sy).abs()) < 48 {
            if self.landscape {
                self.landscape = false;
            } else if y < 236 && x < 156 {
                return true;
            } else if y < 236 && x > 560 && self.state.frame.is_some() {
                self.landscape = true;
            } else if (1200..=1390).contains(&y) {
                match x {
                    ..=232 => self.driver.seek_rel_ms(-10000),
                    488.. => self.driver.seek_rel_ms(10000),
                    _ => self.play(),
                }
            } else if (255..900).contains(&y) && self.state.frame.is_some() {
                self.play();
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_and_explicit_player_links_only() {
        assert!(source("https://video.example/demo.MP4?part=2").is_some());
        assert!(source("https://video.example/page?file=demo.mp4").is_none());
        assert!(source("http://127.0.0.1/video.mp4").is_none());
        assert!(source("https://www.youtube.com/watch?v=Abcdef01234&lb_play=1").is_some());
        assert!(source("https://www.youtube.com/watch?v=Abcdef01234").is_none());
        assert!(source("https://www.youtube.com.example/watch?v=Abcdef01234&lb_play=1").is_none());
        assert_eq!(time_at(360, 60000), 30000);
        assert_eq!(time_at(700, u32::MAX), u32::MAX);
    }
    #[test]
    fn embedded_mp4_is_tap_to_play() {
        engine::register_names();
        let mut doc = dom::parse(
            r#"<video><source src="a.webm"><source src="/b.mp4"></video><video src="http://other.org/c.mp4"></video>"#,
        );
        links(
            &mut doc,
            &Url::parse("https://example.com/").unwrap(),
            Protection::default(),
        );
        let urls: Vec<_> = (1..=doc.nodes.len())
            .filter_map(|n| doc.attribute(n, "href"))
            .collect();
        assert_eq!(urls, ["https://example.com/b.mp4"]);
    }
}
