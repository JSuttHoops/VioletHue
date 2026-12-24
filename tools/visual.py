"""Render offline HTML with VioletHue and optionally compare with JS-off Chrome."""

import argparse
import json
import statistics
import subprocess
import sys
from html import escape
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tests" / "visual"
WIDTH, HEIGHT = 720, 1368


def measure(data, expected):
    """Text geometry is in physical pixels. Page padding and trailing space are excluded."""
    boxes = sorted(data["text"], key=lambda b: b[1])
    rightmost = max((b[2] for b in boxes), default=0)
    leftmost = min((b[0] for b in boxes), default=0)
    overlap = gap = 0
    images = data.get("image_boxes", [])
    for left, _, right, _ in images:
        leftmost = min(leftmost, left)
        rightmost = max(rightmost, right)
    bottom = boxes[0][1] if boxes else 0
    active = []
    for box in boxes:
        x, y, r, b, _ = box
        gap = max(gap, y - bottom)
        bottom = max(bottom, b)
        active = [p for p in active if p[3] > y + 3]
        for left, _, right, _, _ in active:
            if min(r, right) - max(x, left) > 3:
                overlap += 1
        active.append(box)
        for left, top, right, base in images:
            if min(r, right) - max(x, left) > 3 and min(b, base) - max(y, top) > 3:
                overlap += 1
    decoded = data.get("decoded")
    return {
        "max_gap": gap,
        "overlaps": overlap,
        "overflow": max(0, rightmost - WIDTH, -leftmost),
        "missing_images": None
        if decoded is None
        else max(0, expected["images"] - decoded),
        "extra_markers": max(0, data["bullets"] - expected["bullets"]),
    }


def check(data, expected):
    problems = []
    for key in ["overflow", "overlaps", "missing_images", "extra_markers"]:
        if data[key] != 0:
            problems.append(f"{key} = {data[key]}")
    if data["images"] != expected["images"]:
        problems.append("image count changed")
    if data["bullets"] != expected["bullets"]:
        problems.append("marker count changed")
    if data["max_gap"] > expected["max_gap"]:
        problems.append("excess vertical space")
    boxes = {s: (x, y, r, b) for x, y, r, b, s in data["text"] if b > 0 and y < HEIGHT}
    for word in expected.get("visible", []):
        if word not in boxes:
            problems.append(f"missing {word}")
    for word in expected.get("absent", []):
        if word in boxes:
            problems.append(f"unexpected {word}")
    for a, b in expected.get("rows", []):
        if (
            a not in boxes
            or b not in boxes
            or abs(boxes[a][1] - boxes[b][1]) > 3
            or boxes[a][2] >= boxes[b][0]
        ):
            problems.append(f"row broken between {a} and {b}")
    for word, (l, t, r, b) in expected.get("bounds", {}).items():
        if word not in boxes or not (
            l <= boxes[word][0] <= r and t <= boxes[word][1] <= b
        ):
            problems.append(f"{word} misplaced")
    return problems


def render(exe, fixture, target, runs):
    import psutil

    samples = []
    peaks = []
    for _ in range(runs):
        with subprocess.Popen(
            [str(exe.resolve()), str(fixture)], stdout=subprocess.PIPE
        ) as child:
            # The renderer blocks writing the large RGB buffer while we
            # sample its peak resident set. Each run has a fresh process.
            try:
                header = child.stdout.readline()
                if not header:
                    raise RuntimeError(f"Failed to render {fixture}")
                data = json.loads(header)
                mem = psutil.Process(child.pid).memory_info()
                peaks.append(getattr(mem, "peak_wset", mem.rss))
                samples.append(data["micros"])
                rgb = child.stdout.read()
                if child.wait() or len(rgb) != WIDTH * HEIGHT * 3:
                    raise RuntimeError("Incomplete frame")
            except BaseException:
                child.kill()
                raise
    Image.frombytes("RGB", (WIDTH, HEIGHT), rgb).save(target)
    data["micros"] = statistics.median(samples)
    data["working_set"] = max(peaks)
    return data


def chrome_frames(files, output):
    from playwright.sync_api import sync_playwright

    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="chrome", headless=True)
        try:
            ctx = browser.new_context(
                java_script_enabled=False,
                viewport={"width": 360, "height": 684},
                device_scale_factor=2,
                is_mobile=True,
                offline=True,
            )
            page = ctx.new_page()
            for path in files:
                page.goto(path.as_uri())
                page.screenshot(path=output / f"{path.stem}-chrome.png")
        finally:
            browser.close()


def report(output, results, runs, live):
    def panel(title, path, note=""):
        return f'<figure><figcaption>{escape(title)}</figcaption><a href="{path}"><img src="{path}" alt="{escape(title)}"></a><p>{escape(note)}</p></figure>'

    parts = [
        """<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>VioletHue · Layout checks</title>
<style>
body{margin:40px auto;max-width:1120px;padding:0 22px;background:#f7f6fc;color:#252337;font:16px/1.55 system-ui}
h1{font-size:clamp(2em,5vw,3.6em);letter-spacing:-.05em;margin:0}h2{margin:40px 0 8px;letter-spacing:-.03em}p{max-width:79ch}
section{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(240px,100%),1fr));gap:22px}
figure{margin:0}img{border-radius:14px;width:100%;box-shadow:0 1px 8px #37204a1a}figcaption{font-weight:600;margin:6px 0 12px}
figure p{font:14px/1.6 system-ui;color:#524c66;margin-top:6px}strong{color:#6038b6}a{color:#6440bf}
</style><strong>VioletHue &nbsp; / &nbsp; Mobile rendering</strong><h1>Layout checks</h1>"""
    ]
    total = sum(not row["failures"] for row in results.values())
    reference = (
        " Chrome uses a 360 × 684 viewport with JavaScript disabled. Its images are visual references."
        if any("chrome" in r for r in results.values())
        else ""
    )
    previous = (
        " A missing decode measurement means the older renderer only reserved image slots."
        if any("before" in r and "decoded" not in r["before"] for r in results.values())
        else ""
    )
    parts.append(
        f'<p><strong>{total} of {len(results)} local pages passed.</strong>{reference} VioletHue checks use the text positions, marker counts and image decodes in <a href="metrics.json">the measurements</a>.</p>'
    )
    parts.append(
        f"<p>Times show median parse, layout and paint over {runs} fresh host processes. Memory shows the largest Windows peak working set. These are development builds.{previous} Gap and overflow use physical pixels. Overlap counts are estimates from text and image boxes.</p>"
    )
    for name, row in results.items():
        parts.append(
            f"<h2>{escape(name.title())} · {escape(', '.join(row['failures']) or 'Passed')}</h2><section>"
        )
        for key, title in [
            ("chrome", "Chrome · JavaScript off"),
            ("before", "VioletHue · Previous"),
            ("after", "VioletHue · Current"),
        ]:
            if key not in row:
                continue
            note = ""
            if key != "chrome":
                d = row[key]
                decoded = d.get("decoded", "unmeasured")
                note = f"{d['micros'] / 1000:.1f} ms · {d['working_set'] / 1048576:.1f} MiB · {d['height']} px tall · {d['max_gap']} px largest text gap · {d['overflow']} px overflow · {d['overlaps']} overlaps · {d['extra_markers']} extra markers · images decoded {decoded}"
            parts.append(panel(title, f"{name}-{key}.png", note))
        parts.append("</section>")
    if live:
        parts.append(
            "<h2>Public pages</h2><p>Separate captures of the same URLs from earlier Chrome and emulator runs and the latest ARM64 build. Content, network conditions and capture times can differ. Only the local pages have automated checks.</p>"
        )
        for idx, row in enumerate(live):
            parts.append(f"<h2>{escape(row['name'])}</h2><section>")
            for key, title in [
                ("chrome", "Chrome · JavaScript off"),
                ("before", "Previous emulator"),
                ("after", "Current emulator"),
            ]:
                image = f"live-{idx}-{key}.png"
                with Image.open(row[key]) as im:
                    im.save(output / image)
                parts.append(panel(title, image))
            parts.append("</section>")
            if row.get("menu"):
                image = f"live-{idx}-menu.png"
                with Image.open(row["menu"]) as im:
                    im.save(output / image)
                parts.append(f'<a href="{image}">View the open navigation menu</a>')
            if row.get("scrolled"):
                image = f"live-{idx}-scrolled.png"
                with Image.open(row["scrolled"]) as im:
                    im.save(output / image)
                parts.append(
                    f'<a href="{image}">Inspect the current page after scrolling</a>'
                )
    (output / "index.html").write_text("\n".join(parts), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--renderer", type=Path, default=ROOT / "target/debug/examples/render.exe"
    )
    parser.add_argument("--before", type=Path, help="previous renderer executable")
    parser.add_argument("--out", type=Path, default=ROOT / "build/visual")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--chrome", action="store_true")
    parser.add_argument(
        "--live",
        type=Path,
        help="Optional JSON array of name, chrome, before, after image paths",
    )
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("runs must be positive")
    output = args.out
    output.mkdir(exist_ok=True, parents=True)
    checks = json.loads((FIXTURES / "checks.json").read_text())
    files = sorted(FIXTURES.glob("*.html"))
    if not files or set(checks) != {p.stem for p in files}:
        parser.error("Each HTML fixture needs matching expectations in checks.json")
    if args.chrome:
        chrome_frames(files, output)
    results = {}
    for fixture in files:
        name = fixture.stem
        row = results[name] = {}
        if args.chrome:
            row["chrome"] = True
        for key, exe in [("before", args.before), ("after", args.renderer)]:
            if not exe:
                continue
            data = render(exe, fixture, output / f"{name}-{key}.png", args.runs)
            data.update(measure(data, checks[name]))
            row[key] = data
        row["failures"] = check(row["after"], checks[name])
        print(name, row["failures"] or "passed")
    (output / "metrics.json").write_text(
        json.dumps(results, indent=2), encoding="utf-8"
    )
    report(
        output,
        results,
        args.runs,
        json.loads(args.live.read_text(encoding="utf-8-sig")) if args.live else None,
    )
    print(output / "index.html")
    return int(any(r["failures"] for r in results.values()))


if __name__ == "__main__":
    sys.exit(main())
