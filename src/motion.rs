//! A monotonic millisecond clock drives both touch feedback and deterministic tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    start: u64,
    length: u64,
    from: f32,
    end: f32,
}
impl Glide {
    pub fn fixed(value: f32) -> Self {
        Self {
            from: value,
            end: value,
            ..Self::default()
        }
    }
    pub fn between(from: f32, end: f32, now: u64, length: u64, reduced: bool) -> Self {
        Self {
            start: now,
            length: if reduced { 0 } else { length },
            from,
            end,
        }
    }
    pub fn value(self, now: u64) -> f32 {
        if !self.moving(now) {
            return self.end;
        }
        let t = now.saturating_sub(self.start) as f32 / self.length as f32;
        self.end + (self.from - self.end) * (1.0 - t).powi(3)
    }
    pub fn moving(self, now: u64) -> bool {
        self.from != self.end && now.saturating_sub(self.start) < self.length
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_is_monotonic_and_can_be_disabled() {
        let g = Glide::between(-2., 4., 40, 260, false);
        assert_eq!(g.value(0), -2.);
        for now in 40..310 {
            assert!(g.value(now) <= g.value(now + 1));
        }
        assert_eq!(g.value(300), 4.);
        assert!(!g.moving(300));
        let off = Glide::between(20., 5., 0, 180, true);
        assert_eq!(off.value(0), 5.);
        assert!(!off.moving(0));
    }
}
