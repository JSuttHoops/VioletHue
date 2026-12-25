"""Exercise the installed ARM64 player against a local, timestamped A/V clip.

Uses the official emulator's speaker output only. The microphone, host sound
devices, the normal emulator profile and system DNS are never involved.
"""

import argparse
import json
import subprocess
import threading
import time
from pathlib import Path

import compare
import numpy as np
import web_fixture

OUT = Path(__file__).resolve().parents[1] / "build" / "av-sync"
RATE = 48000
FPS = 25
SECONDS = 36
BLOCK = 960
CLIP = OUT / "motion.mp4"


def fixture(sample_rate):
    # No music. Each sample block has a unique noise pattern. A brief
    # louder click and a white frame occur together 400 ms into each second.
    noise = np.random.default_rng(54).integers(
        -1400, 1401, RATE * SECONDS, dtype=np.int16
    )
    for second in range(SECONDS):
        mark = RATE * second + RATE * 2 // 5
        noise[mark : mark + 1440] *= 7
    pcm = OUT / "pulses.raw"
    pcm.write_bytes(noise.astype("<i2").tobytes())
    args = [
        "ffmpeg", "-v", "error", "-y",
        "-f", "rawvideo", "-pix_fmt", "gray", "-s", "320x180", "-r", str(FPS), "-i", "-",
        "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", str(pcm),
        "-c:v", "libx264", "-profile:v", "baseline", "-g", "50", "-pix_fmt", "yuv420p",
        "-ac", "2", "-ar", str(sample_rate), "-c:a", "aac", "-b:a", "160k",
        "-movflags", "+faststart", str(CLIP),
    ]  # fmt: skip
    with subprocess.Popen(args, stdin=subprocess.PIPE) as ff:
        for frame in range(SECONDS * FPS):
            pixels = np.full(
                (180, 320), 235 if frame % FPS in (10, 11) else 45, np.uint8
            )
            # Binary frame number bracketed by a fixed bright and dark cell.
            for i, bit in enumerate([1, *[(frame >> j) & 1 for j in range(10)], 0]):
                pixels[75:105, 16 + i * 24 : 40 + i * 24] = 250 if bit else 5
            ff.stdin.write(pixels.tobytes())
        ff.stdin.close()
        if ff.wait():
            raise RuntimeError("Failed to encode fixture")
    return CLIP.read_bytes()


def read_id(row):
    bits = [int(row[int((28 + 24 * i) * 720 / 320) * 4] > 128) for i in range(12)]
    if not bits[0] or bits[-1]:
        return -1
    return sum(bit << i for i, bit in enumerate(bits[1:-1]))


class Trace:
    def __init__(self, guest):
        from emulator_audio import AudioRing

        self.guest = guest
        self.ring = AudioRing(guest.ram)
        self.samples, self.frames, self.actions = [], [], []
        self.done = threading.Event()
        self.thread = threading.Thread(target=self.record)

    def record(self):
        from emulator import FRAME_ADDR, FRAME_BYTES, WIDTH

        row_addr = FRAME_ADDR + 578 * WIDTH * 4
        seq_addr = FRAME_ADDR + FRAME_BYTES + 12
        last = None
        deadline = self.start
        while not self.done.is_set():
            now = time.perf_counter()
            if now >= deadline:
                self.samples.append((now - self.start, self.ring.playback(BLOCK)))
                deadline += BLOCK / RATE
            seq = self.guest.ram.word(seq_addr)
            if seq != last:
                row = self.guest.ram.read(row_addr, WIDTH * 4)
                if self.guest.ram.word(seq_addr) == seq:
                    # Same presentation acknowledgement as read_frame_snapshot.
                    self.guest.ram.put(seq_addr + 4, seq)
                    self.frames.append((now - self.start, read_id(row)))
                    last = seq
            time.sleep(0.003)

    def tap(self, link, label, x, y, end_x=None):
        if link.command(2)["fg"] != compare.APP:
            raise RuntimeError("VioletHue left the foreground")
        if end_x is None:
            link.gesture(x, y)
        else:
            link.gesture(x, y, x2=end_x, y2=y, ms=400)
        self.actions.append((time.perf_counter() - self.start, label))

    def exercise(self, link):
        self.start = time.perf_counter()
        self.thread.start()
        try:
            self.tap(link, "start", 119, 276)
            deadline = time.perf_counter() + 15
            while not any(i > 0 for _, i in self.frames):
                if time.perf_counter() >= deadline:
                    raise RuntimeError("No timed video frames")
                time.sleep(0.05)
            time.sleep(3)
            self.guest.frame()[1].save(OUT / "playing.png")
            self.tap(link, "pause", 360, 1295)
            time.sleep(1.25)
            self.tap(link, "resume", 360, 1295)
            time.sleep(3.5)
            self.tap(link, "forward", 565, 1295)
            time.sleep(3.5)
            self.tap(link, "back", 142, 1295)
            time.sleep(3.5)
            self.tap(link, "pause2", 360, 1295)
            time.sleep(0.8)
            self.tap(link, "preview", 464, 1065)
            time.sleep(1.3)
            self.tap(link, "resume-seek", 360, 1295)
            time.sleep(4)
            self.tap(link, "seek", 204, 1065)
            time.sleep(4)
            self.tap(link, "drag", 270, 1065, end_x=360)
            time.sleep(2.5)
            self.tap(link, "near-end", 637, 1065)
            time.sleep(3.8)
            self.tap(link, "replay", 360, 1295)
            time.sleep(3)
            self.tap(link, "close", 74, 158)
            time.sleep(1)
        finally:
            self.done.set()
            self.thread.join()
            np.savez(
                OUT / "trace.npz",
                audio=np.frombuffer(
                    b"".join(d for _, d in self.samples), "<i2"
                ).reshape(-1, BLOCK, 2),
                times=[t for t, _ in self.samples],
                frames=self.frames,
                actions=json.dumps(self.actions),
            )


def offsets(frames, times, audio, reference):
    """Compare each newly displayed frame to the PCM playing at that instant."""
    from scipy.signal import correlate

    previous = -1
    for now, frame in frames:
        if previous == frame:
            continue
        previous = frame
        index = np.searchsorted(times, now, side="right") - 1
        if index < 0 or not np.any(audio[index]):
            continue
        packet = audio[index]
        # Normalized cross-correlation finds the source sample even after
        # AAC decoding and the guest's volume adjustment. Ignore weak matches.
        start = max(0, round((frame / FPS - 1.5) * RATE))
        region = reference[start : round((frame / FPS + 1.5) * RATE)]
        if len(region) < BLOCK:
            continue
        dots = correlate(region, packet, "valid", method="fft")
        energy = np.cumsum(np.r_[0.0, region.astype(float) ** 2])
        norm = np.sqrt(energy[BLOCK:] - energy[:-BLOCK]) * np.linalg.norm(packet)
        score = dots / np.maximum(1, norm)
        peak = int(np.argmax(score))
        if score[peak] >= 0.5:
            audio_time = (start + peak) / RATE + now - times[index]
            yield 1000 * (audio_time - frame / FPS)


def verify():
    with np.load(OUT / "trace.npz") as trace:
        times = trace["times"]
        audio = trace["audio"].astype(np.float32)
        frames = trace["frames"]
        actions = json.loads(str(trace["actions"]))
    decoded = subprocess.check_output(
        [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            str(CLIP),
            "-vn",
            "-ac",
            "1",
            "-ar",
            str(RATE),
            "-f",
            "s16le",
            "-",
        ]
    )
    reference = np.frombuffer(decoded, "<i2").astype(np.float32)
    audible = np.max(np.abs(audio), axis=1) > 6
    details = {}
    errors = []
    position = 0.0
    for (start, name), (end, _) in zip(actions, actions[1:] + [[times[-1], ""]]):
        visible = frames[
            (frames[:, 0] >= start) & (frames[:, 0] < end) & (frames[:, 1] >= 0)
        ]
        phase = (times >= start) & (times < end)
        result = details[name] = {}
        if name in ("pause", "pause2", "preview", "close"):
            active = times[phase & audible.any(axis=1)]
            tail = float(active[-1] - start) if len(active) else 0.0
            result["last_audio_ms"] = round(tail * 1000)
            if tail > 0.25 or (name == "preview" and len(active)):
                errors.append(f"{name} continued playing audio")
            if name.startswith("pause") and len(visible):
                # Allow for the emulator's input latency before the UI stops.
                extra = max(0.0, start + tail - visible[-1, 0])
                result["audio_after_freeze_ms"] = round(extra * 1000)
                if extra > 0.080:
                    errors.append(f"{name} audible after the picture stopped")
            if name != "close" and len(visible):
                position = visible[-1, 1] / FPS
                if np.ptp(visible[:, 1]) > 6 and name != "preview":
                    errors.append(f"{name} continued playing video")
            if name == "preview" and abs(position - 24) > 0.12:
                errors.append("Paused seek missed its target")
        else:
            target = {
                "start": 0,
                "forward": position + 10,
                "back": position - 10,
                "seek": 9,
                "drag": 18,
                "replay": 0,
                "near-end": 34,
            }.get(name, position)
            hits = np.flatnonzero(np.abs(visible[:, 1] / FPS - target) < 0.5)
            if not len(hits):
                errors.append(f"{name} missed {target:.2f}s")
                continue
            visible = visible[hits[0] :]
            position = visible[-1, 1] / FPS
            delta = np.array(list(offsets(visible, times, audio[:, :, 0], reference)))
            signal = audible[phase & (times >= visible[0, 0])]
            if name == "near-end":
                if (
                    position < SECONDS - 0.15
                    or audible[phase & (times > end - 0.5)].any()
                ):
                    errors.append("Playback did not finish cleanly")
                signal = audible[
                    phase & (times >= visible[0, 0]) & (times < visible[0, 0] + 1.8)
                ]
            result["matched"] = len(delta)
            result["largest_frame_step"] = int(
                np.max(np.diff(visible[:, 1]), initial=0)
            )
            if result["largest_frame_step"] > 4:
                errors.append(f"{name} skipped more than three frames at once")
            result["audio_percent"] = (
                round(float(np.mean(signal.all(axis=1))) * 100, 1) if len(signal) else 0
            )
            if (
                len(delta) < max(20, len(np.unique(visible[:, 1])) * 0.8)
                or result["audio_percent"] < 90
            ):
                errors.append(f"{name} insufficient audio/video matches")
            if len(delta):
                result["median_ms"] = round(float(np.median(delta)), 1)
                p95 = np.percentile(abs(delta), 95)
                result["p95_abs_ms"] = round(float(p95), 1)
                if p95 > 80:
                    errors.append(f"{name} 95th percentile exceeds two video frames")
        print(name, result, flush=True)
    (OUT / "summary.json").write_text(
        json.dumps(details, indent=2) + "\n", encoding="utf-8"
    )
    if errors:
        raise RuntimeError(", ".join(errors))


def run():
    OUT.mkdir(exist_ok=True, parents=True)
    compare.RESULTS = OUT
    compare.STATE = OUT / "profile"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sample-rate", choices=(44100, 48000), type=int, default=RATE)
    clip = fixture(parser.parse_args().sample_rate)
    with (
        compare.boot() as link,
        compare.fixture_site(link.guest.network, web_fixture.handler(clip)),
    ):
        program = compare.PROGRAM.read_bytes()
        print(link.install(compare.APP, "VioletHue", program), flush=True)
        compare.launch_and_submit(link, compare.APP)
        compare.await_frame(
            link.guest,
            lambda im: im.getpixel((75, 256)) == (238, 232, 255),
            15,
            compare.check_prompt(link, compare.APP, True),
        )
        time.sleep(0.6)
        Trace(link.guest).exercise(link)
    verify()


if __name__ == "__main__":
    run()
