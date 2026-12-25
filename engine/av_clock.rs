//! Schedule decoded stereo PCM against the same clock as the video frames.
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

const BYTES_PER_FRAME: usize = 4; // stereo s16, 48 kHz
const SAMPLES_PER_MS: usize = 48;
const STEP: Duration = Duration::from_millis(20);
const PACKET: usize = STEP.as_millis() as usize * SAMPLES_PER_MS * BYTES_PER_FRAME;
type Anchor = Option<(Instant, i64)>;

/// A synchronous range read can stop both streams. Leave the normal frame
/// scheduling jitter alone and move the common origin only for long refills.
pub fn after_refill(anchor: &mut Anchor, blocked: Duration) {
    if let Some((start, _)) = anchor
        && blocked >= Duration::from_millis(100)
    {
        *start += blocked;
    }
}

pub fn due(anchor: &mut Anchor, pts: i64, now: Instant) -> Instant {
    let (start, origin) = *anchor.get_or_insert((now, pts));
    // A broken timestamp must not block the bounded queue indefinitely.
    let offset = Duration::from_millis(pts.saturating_sub(origin).max(0) as u64);
    start
        .checked_add(offset)
        .unwrap_or(now)
        .min(now + Duration::from_millis(500))
}

fn skip_bytes(late: Duration) -> usize {
    // Tolerate one block of scheduling jitter. Discard older samples on
    // stereo frame boundaries instead of queuing sound from the past.
    let missed = late.saturating_sub(STEP).min(STEP);
    missed.as_millis() as usize * SAMPLES_PER_MS * BYTES_PER_FRAME
}

pub fn play(
    output: &mut impl Write,
    pcm: &[u8],
    mut deadline: Instant,
    cancelled: impl Fn() -> bool,
) -> std::io::Result<()> {
    for block in pcm.chunks(PACKET) {
        // Once submitted to VioletOS, audio can't be recalled on pause or seek.
        loop {
            if cancelled() {
                return Ok(());
            }
            let now = Instant::now();
            if now >= deadline {
                let skip = skip_bytes(now - deadline);
                if skip < block.len() {
                    output.write_all(&block[skip..])?;
                }
                break;
            }
            thread::sleep((deadline - now).min(STEP));
        }
        deadline += STEP;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_uses_video_origin_even_after_seek() {
        let now = Instant::now();
        let mut anchor = Some((now, 10_000));
        assert_eq!(due(&mut anchor, 10_020, now), now + STEP);
        anchor = None;
        assert_eq!(due(&mut anchor, 2_100, now), now);
        assert_eq!(anchor, Some((now, 2_100)));
        assert!(due(&mut anchor, i64::MAX, now) <= now + Duration::from_millis(500));
    }

    #[test]
    fn range_stalls_shift_audio_and_video_together() {
        let now = Instant::now();
        let mut anchor = Some((now, 2_000));
        after_refill(&mut anchor, STEP);
        assert_eq!(anchor, Some((now, 2_000)));
        let stall = Duration::from_millis(320);
        after_refill(&mut anchor, stall);
        assert_eq!(anchor, Some((now + stall, 2_000)));
        assert_eq!(due(&mut anchor, 2_020, now + stall), now + stall + STEP);
    }

    #[test]
    fn late_audio_skips_whole_samples_and_cancelled_packets_stay_silent() {
        assert_eq!(skip_bytes(STEP), 0);
        assert_eq!(
            skip_bytes(Duration::from_millis(25)),
            5 * 48 * BYTES_PER_FRAME
        );
        assert_eq!(skip_bytes(Duration::from_millis(250)), PACKET);
        let mut out = Vec::new();
        play(&mut out, &[1; PACKET], Instant::now(), || true).unwrap();
        assert!(out.is_empty());
    }
}
