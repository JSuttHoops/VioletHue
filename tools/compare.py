"""Loopback-only cold and warm page timings with the same content in each browser."""

import argparse
import hashlib
import json
import re
import statistics
import sys
import threading
import time
from contextlib import contextmanager
from decimal import ROUND_HALF_UP, Decimal
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import SimpleNamespace

from PIL import ImageChops

# TEST-NET-1 is only used as a label for the emulator relay. An IP literal
# lets both net stacks use one test mapping without a DNS round trip.
TARGET = "192.0.2.1:80"
URL = "http://192.0.2.1/"
ROOT = Path(__file__).resolve().parents[3]
APP = "violethue"
TAB_LIMIT = 12
STOCK = "ladybird"
PROGRAM = ROOT / "build" / APP / APP
RESULTS = Path(__file__).resolve().parents[1] / "build" / "comparison"
STATE = RESULTS / "profile"
sys.path.insert(0, str(ROOT))

# The system prompt in a fresh, isolated official image. Only a complete
# match with the expected app name, permission, reason and buttons can pass.
PROMPT = "f05f2a1d7666e0594e56bc3bb6e95d8b9174e1be1699667235ee64320d955604"
PAPER = (199, 237, 218)
INK = (38, 55, 73)
HTML = b"""<!doctype html><meta charset=utf-8><title>Along the coast</title>
<body style="background-color:#c7edda;color:#263749">
<h1>Along the coast</h1>
<p>Follow the path above the cliffs to the lighthouse. At low tide the sea leaves tiny pools between the rocks.</p>
<p><a href="/two">Read the next story</a></p></body>"""
SECOND_PAPER = (250, 227, 194)
SECOND_HTML = b"""<!doctype html><meta charset=utf-8><title>Low tide</title>
<body style="background-color:#fae3c2;color:#263749">
<h1>Low tide</h1>
<p>The lighthouse looks out onto a quiet beach. At dusk, the path along the rocks disappears into the water.</p></body>"""


@contextmanager
def article(relay, stress=False, reload_on_return=False):
    """Route only this fixture on this guest. Do not touch system DNS."""
    paths = ["/", "/", "/two"] if reload_on_return else ["/", "/two"]
    if stress:
        paths += ["/", "/two"] + [f"/{n}" for n in range(3, TAB_LIMIT + 1)]
    requests = []
    unexpected = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            # Enforce navigation order, including a real second request.
            index = len(requests)
            if index >= len(paths) or self.path != paths[index]:
                unexpected.append(self.path)
                self.send_error(404)
                return
            body = SECOND_HTML if self.path == "/two" else HTML
            requests.append(time.monotonic())
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    with fixture_site(relay, Handler):
        yield requests
    if unexpected:
        raise RuntimeError(f"Unexpected requests in test profile: {unexpected!r}")


@contextmanager
def fixture_site(relay, handler):
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        old = relay.hosts
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            relay.hosts = {**old, TARGET: f"127.0.0.1:{server.server_port}"}
            yield
        finally:
            relay.hosts = old
            server.shutdown()
            worker.join()


def is_article(image, paper=PAPER):
    """Require the page background and legible ink in the document area."""
    if image.getpixel((200, 890)) != paper:
        return False
    region = image.crop((12, 192, 680, 620))
    return sum(n for n, c in region.getcolors(65536) or [] if c == INK) >= 100


def next_link(image):
    """Hit the only blue link in the page, independent of the browser's font metrics."""
    red, green, blue = image.crop((12, 190, 640, 790)).split()
    mask = ImageChops.darker(
        ImageChops.subtract(blue, red), ImageChops.subtract(blue, green)
    ).point(lambda v: 255 if v > 55 else 0)
    bounds = mask.getbbox()
    if bounds is None or mask.histogram()[255] < 100:
        raise RuntimeError("The benchmark link was not painted")
    x0, y0, x1, y1 = bounds
    return (x0 + x1) // 2 + 12, (y0 + y1) // 2 + 190


def await_frame(guest, matches, timeout, observe=None):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        frame = guest.frame()[1].convert("RGB")
        if matches(frame):
            return frame
        if observe:
            observe(frame)
        time.sleep(0.025)
    raise TimeoutError("Expected benchmark frame did not appear")


def wait_foreground(link, name=None, timeout=120, *, first_frame=True):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if link.guest.keyboard.ready():
            info = link.command(2)
            if info.get("locked"):
                raise RuntimeError(
                    "Unlock the separate test profile in the viewer first"
                )
            if (
                info.get("fg")
                and (not name or info["fg"] == name)
                and not info.get("covers")
                and not info.get("asleep")
                # Violet's frames.flips is reset at each reporting interval.
                # A still document can stay at zero until the next gesture.
                and (not first_frame or info.get("presents"))
            ):
                return info["fg"]
        time.sleep(0.025)
    raise TimeoutError(f"Foreground app {name or 'Home'} did not become ready")


@contextmanager
def boot():
    from vdev.config import BUNDLE, CACHE, HOST, QEMU
    from vdev.transport import Channel

    sys.path.insert(0, str(HOST))
    import emulator as host

    host.CACHE = CACHE
    STATE.mkdir(parents=True, exist_ok=True)
    args = SimpleNamespace(qemu=None, bundle=None, state=STATE)
    binary, image, state, identity = host.resolve_launch(args)
    if (binary, image, identity, state) != (QEMU, BUNDLE, "official", STATE):
        raise RuntimeError("Expected the verified stock guest and a dedicated profile")
    with host.StateLock(state):
        host.bind_profile(state, identity)
        first = not (state / "emulator.disk").exists()
        guest = host.Emulator(binary, image, state, diagnostics=True)
        try:
            guest.wait_frame()
            if first:
                host.apply_studio_preferences(guest, timeout=120)
            link = Channel(guest)
            wait_foreground(link, "home")
            yield link
        except Exception:
            guest.frame()[1].save(RESULTS / "failure.png")
            raise
        finally:
            guest.close()


def permission(image):
    return hashlib.sha256(image.crop((40, 520, 680, 1080)).tobytes()).hexdigest()


def check_prompt(link, app, setup):
    guest = link.guest
    answered = False

    def observe(im):
        nonlocal answered
        if answered or im.getpixel((400, 925)) != (209, 176, 254):
            return
        im.save(RESULTS / "permission.png")
        if not setup or app != APP or not PROMPT or permission(im) != PROMPT:
            raise RuntimeError(
                "Network permission pending. Inspect the dedicated guest's permission.png."
            )
        time.sleep(1.5)
        if permission(guest.frame()[1].convert("RGB")) != PROMPT:
            raise RuntimeError("Permission sheet changed")
        answered = True
        link.gesture(510, 966)

    return observe


def launch_and_submit(link, app, url=URL):
    from emulator_keyboard import KEYS

    guest = link.guest
    start = time.monotonic()
    link.command(5, app)
    wait_foreground(link, app, first_frame=False)
    if app == STOCK:
        stock = await_frame(
            guest,
            lambda im: (
                im.getpixel((44, 114)) in ((240, 240, 240), (243, 242, 237))
                and im.getpixel((44, 114)) == im.getpixel((100, 1544))
            ),
            30,
        )
        frame = time.monotonic()
        cream = stock.getpixel((44, 114))
        wait_foreground(link, app, first_frame=False)
        link.gesture(154, 115)
        await_frame(guest, lambda im: im.getpixel((100, 1544)) != cream, 12)
    else:
        await_frame(guest, lambda im: im.getpixel((2, 1298)) == (220, 221, 230), 30)
        frame = time.monotonic()
    edit = time.monotonic()
    print(f"{app} ready to type {edit - start:.3f} s", flush=True)
    wait_foreground(link, app, first_frame=False)
    link.type_text(url)
    wait_foreground(link, app, first_frame=False)
    submit = time.monotonic()
    link.command(4, a=0x100 | KEYS["Return"], b=2)
    return start, frame, edit, submit


def benchmark(link, app, setup=False, resume=False, stress=False):
    guest = link.guest
    observe = check_prompt(link, app, setup)
    reload_on_return = resume and app == APP
    with article(guest.network, stress, reload_on_return) as requests:
        start, frame, edit, submit = launch_and_submit(link, app)
        im = await_frame(guest, is_article, 36, observe)
        paint = time.monotonic()
        if len(requests) != 1 or not submit <= requests[0] <= paint:
            raise RuntimeError("Expected one new article request")
        im.save(RESULTS / f"{app}.png")
        row = {
            "app": app,
            "launch_to_field_s": frame - start,
            "launch_to_edit_s": edit - start,
            "submit_to_request_s": requests[0] - submit,
            "request_to_text_s": paint - requests[0],
            "submit_to_text_s": paint - submit,
            "launch_to_text_s": paint - start,
        }
        if resume:
            wait_foreground(link, app, first_frame=False)
            pid = link.command(2)["fgPid"]
            link.command(6)
            wait_foreground(link, "home", first_frame=False)
            await_frame(guest, lambda im: not is_article(im), 10)
            time.sleep(21)
            wait_foreground(link, "home", first_frame=False)
            again = time.monotonic()
            link.command(5, app)
            wait_foreground(link, app, first_frame=False)

            def restored(image):
                return is_article(image) and len(requests) == 1 + int(reload_on_return)

            im = await_frame(guest, restored, 20)
            row["resume_s"] = time.monotonic() - again
            if link.command(2)["fgPid"] != pid:
                raise RuntimeError("Process restarted")
            if reload_on_return and requests[1] < again:
                raise RuntimeError("Page loaded while in the background")
            row["froze"] = f"lifecycle: froze {app} (pid {pid})" in guest.guest_log()
        x, y = next_link(im)
        wait_foreground(link, app, first_frame=False)
        tapped = time.monotonic()
        link.gesture(x, y)
        second = await_frame(
            guest, lambda im: is_article(im, SECOND_PAPER), 36, observe
        )
        end = time.monotonic()
        if (
            len(requests) != 2 + int(reload_on_return)
            or not tapped <= requests[-1] <= end
        ):
            raise RuntimeError("Expected one new link request")
        row["link_to_text_s"] = end - tapped
        second.save(RESULTS / f"{app}-next.png")
        for tag, main, surface in re.findall(
            r"VioletHue sample (field|page) [0-9]+ms main=([0-9]+)KiB surface=([0-9]+)KiB",
            guest.guest_log(),
        ):
            row[tag + "_kib"] = int(main)
            row["display_kib"] = int(surface)
        if stress:
            check_sleep(link, observe, requests)
        return {k: round(v, 3) if type(v) == float else v for k, v in row.items()}


def check_sleep(link, observe, requests):
    """Observe one live layout, a sleeping record, then a real reload."""
    from emulator_keyboard import KEYS

    guest = link.guest

    def tap(x, y):
        wait_foreground(link, APP, first_frame=False)
        link.gesture(x, y)

    def deck():
        tap(562, 1510)
        await_frame(guest, lambda im: im.getpixel((360, 1394)) == (255, 255, 255), 15)
        time.sleep(0.5)

    def sample(name, count, timeout, tabs=2):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            for line in guest.guest_log().splitlines():
                if (
                    f"VioletHue sample {name} " in line
                    and f"tabs={tabs} live={count}" in line
                ):
                    print(line, flush=True)
                    return
            time.sleep(0.25)
        raise TimeoutError(f"No {name} sample with {count} active layout(s)")

    def new_reader(url):
        deck()
        tap(360, 1445)
        await_frame(guest, lambda im: im.getpixel((2, 1298)) == (220, 221, 230), 15)
        wait_foreground(link, APP, first_frame=False)
        link.type_text(url)
        wait_foreground(link, APP, first_frame=False)
        link.command(4, a=0x100 | KEYS["Return"], b=2)

    new_reader(URL)
    await_frame(guest, is_article, 30, observe)
    sample("sleeping", 1, 8)
    if len(requests) != 3:
        raise RuntimeError("An inactive tab made a request")
    deck()
    wait_foreground(link, APP, first_frame=False)
    link.gesture(167, 680, 604, 680, 360)
    time.sleep(0.6)
    guest.frame()[1].save(RESULTS / "sleeping-tab.png")
    if len(requests) != 3:
        raise RuntimeError("Previewing a tab must not fetch it")
    start = time.monotonic()
    tap(300, 600)
    restored = await_frame(guest, lambda im: is_article(im, SECOND_PAPER), 30, observe)
    sample("resumed", 1, 8)
    if len(requests) != 4 or requests[3] < start:
        raise RuntimeError("Expected exactly one request on resume")
    restored.save(RESULTS / "resumed-tab.png")
    print(
        "PASS: two tabs, one live layout while idle, one request to resume", flush=True
    )

    for n in range(3, TAB_LIMIT + 1):
        start = time.monotonic()
        new_reader(URL + str(n))
        await_frame(guest, is_article, 30, observe)
        if len(requests) != n + 2 or requests[-1] < start:
            raise RuntimeError(f"Expected one navigation for tab {n}")
        print(f"Opened reading tab {n}", flush=True)
    sample("full-deck", 1, 8, TAB_LIMIT)
    deck()
    guest.frame()[1].save(RESULTS / "twelve-tabs.png")
    if len(requests) != TAB_LIMIT + 2:
        raise RuntimeError("A preview or idle tab fetched a document")
    print("PASS: twelve tabs, one live layout", flush=True)


def run(app, setup, resume, stress=False):
    with boot() as link:
        if setup:
            program = PROGRAM.read_bytes()
            result = link.install(APP, "VioletHue", program)
            if not (
                result.get("persisted")
                and result.get("name") == APP
                and result.get("bytes") == len(program)
            ):
                raise RuntimeError("No persisted install receipt")
            print(f"Installed {len(program):,} bytes in comparison profile", flush=True)
        row = benchmark(link, app, setup, resume, stress)
        print("Setup only" if setup else "Run", json.dumps(row), flush=True)
        return row


def medians(rows, app):
    samples = [r for r in rows if r["app"] == app]

    # Use the logged milliseconds so CSV and terminal summaries agree
    # when the middle two observations are a millisecond apart.
    def middle(key):
        value = statistics.median(Decimal(str(r[key])) for r in samples)
        return float(value.quantize(Decimal("0.001"), rounding=ROUND_HALF_UP))

    return {k: middle(k) for k in samples[0] if k.endswith("_s")}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument(
        "--setup",
        action="store_true",
        help="Install in the dedicated test profile and grant network for the loopback test",
    )
    cli.add_argument("--runs", type=int, choices=range(1, 16), default=1)
    cli.add_argument("--app", choices=(STOCK, APP, "both"), default="both")
    cli.add_argument("--resume", action="store_true")
    cli.add_argument(
        "--stress",
        action="store_true",
        help="Test immediate tab release, restore, and twelve tabs without loading their previews",
    )
    options = cli.parse_args()
    if options.stress and (
        options.setup or options.resume or options.runs != 1 or options.app == STOCK
    ):
        cli.error("Run --stress on its own, after --setup")
    if options.stress:
        run(APP, False, False, True)
        return
    if options.setup:
        run(APP, True, False)
        return
    apps = [STOCK, APP] if options.app == "both" else [options.app]
    rows = []
    for n in range(options.runs):
        for app in apps if n % 2 == 0 else apps[::-1]:
            rows.append(run(app, False, options.resume))
    for app in apps:
        print(app, "median", json.dumps(medians(rows, app)), flush=True)


if __name__ == "__main__":
    main()
