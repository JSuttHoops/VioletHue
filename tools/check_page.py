"""Exercise an HTTP redirect, linked CSS, an image and a relative navigation offline."""

import argparse
import io
import time
from http.server import BaseHTTPRequestHandler

import compare as bench
from PIL import Image

PAPER = (246, 234, 212)
FLAG = (223, 93, 40)
ESSAY = b"""<!doctype html><meta charset="UTF-8"><title>Signal flags</title>
<link rel="stylesheet" href="../article.css" media="screen">
<link rel="stylesheet" href="../print.css" media="print">
<body><article><h1>Signal flags</h1>
<p>Bright shapes tell ships where to find a safe harbour. An orange square is easy to spot on the water.</p>
<img src="flag.png" width="80" height="64" alt="An orange flag">
<p><a href="../two">Read the next story</a></p>
</article><script src="/ignored.js"></script></body>"""
SPACER = b"<p>Sea.</p>" * 32
SECOND = bench.SECOND_HTML.replace(
    b"</body>",
    b'<p><a href="#notes">Jump to field notes</a></p>'
    + SPACER
    + b'<h2 id="notes" style="color:#166d44">Field notes</h2>'
    + SPACER
    + b"</body>",
)
CSS = b"body {background-color:#f6ead4; color:#263749;}"


def routes():
    # An unambiguous colour swatch for the decoder and display assertion.
    buf = io.BytesIO()
    Image.new("RGB", (80, 64), FLAG).save(buf, format="PNG")
    return {
        "/": ("text/plain", b""),
        "/news/index": ("text/html", ESSAY),
        "/article.css": ("text/css", CSS),
        "/news/flag.png": ("image/png", buf.getvalue()),
        "/two": ("text/html", SECOND),
    }


def server(requests):
    resources = routes()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            if self.path not in resources:
                self.send_error(404)
                return
            mime, body = resources[self.path]
            if self.path == "/":
                self.send_response(302)
                self.send_header("Location", "/news/index")
            else:
                self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    return Handler


def painted(frame):
    if not bench.is_article(frame, PAPER):
        return False
    pixels = frame.crop((0, 175, 720, 1280)).getcolors(65536) or []
    return sum(n for n, colour in pixels if colour == FLAG) >= 2048


def check(link, app):
    guest = link.guest
    hits = []
    observe = bench.check_prompt(link, app, False)
    with bench.fixture_site(guest.network, server(hits)):
        _, _, _, submit = bench.launch_and_submit(link, app)
        im = bench.await_frame(guest, painted, 35, observe)
        elapsed = time.monotonic() - submit
        im.save(bench.RESULTS / f"{app}-image.png")
        if app == bench.APP:
            # Read locally and return to the exact styled page without I/O.
            for expected in [(248, 246, 239), PAPER]:
                bench.wait_foreground(link, app, first_frame=False)
                link.gesture(662, 1511)
                bench.await_frame(
                    guest, lambda f: f.getpixel((48, 1110)) == (232, 231, 238), 8
                )
                link.gesture(101, 1290)
                bench.await_frame(
                    guest, lambda f, colour=expected: f.getpixel((30, 96)) == colour, 8
                )
            im = bench.await_frame(guest, painted, 10, observe)
        bench.wait_foreground(link, app, first_frame=False)
        link.gesture(*bench.next_link(im))
        second = bench.await_frame(
            guest, lambda f: bench.is_article(f, bench.SECOND_PAPER), 20, observe
        )
        if app == bench.APP:
            # Neither a local fragment nor Back should reload the page.
            bench.wait_foreground(link, app, first_frame=False)
            link.gesture(*bench.next_link(second))

            def notes(frame):
                colours = frame.crop((0, 75, 680, 480)).getcolors(65536) or []
                return sum(n for n, c in colours if c == (22, 109, 68)) >= 80

            marker = bench.await_frame(guest, notes, 10, observe)
            marker.save(bench.RESULTS / "violethue-fragment.png")
            link.gesture(51, 1510)
            top = bench.await_frame(
                guest,
                lambda f: bench.is_article(f, bench.SECOND_PAPER) and not notes(f),
                10,
                observe,
            )
            if bench.next_link(top) != bench.next_link(second):
                raise RuntimeError("Back did not restore the original offset")
            print(
                "VioletHue Reader, local fragment and Back reused the original pages.",
                flush=True,
            )
    if hits != list(routes()):
        raise RuntimeError(f"Unexpected request sequence {hits!r}")
    print(
        f"{app} redirect, stylesheet, visible PNG and relative link passed. First article with image in {elapsed:.3f} s.",
        flush=True,
    )


def example(link, app):
    # Optional public-network diagnostic. Keep this outside the local timings.
    observe = bench.check_prompt(link, app, False)
    _, _, _, submit = bench.launch_and_submit(link, app, "https://example.com/")

    def visible(im):
        if im.getpixel((20, 320)) != (238, 238, 238):
            return False
        region = im.crop((12, 195, 703, 1000)).convert("L")
        return sum(region.histogram()[:116]) >= 600

    page = bench.await_frame(link.guest, visible, 60, observe)
    elapsed = time.monotonic() - submit
    page.save(bench.RESULTS / f"{app}-example.png")
    print(
        f"{app} example.com HTTPS frame in {elapsed:.3f} s. See the local capture.",
        flush=True,
    )


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--app", choices=(bench.APP, bench.STOCK, "both"), default="both")
    cli.add_argument(
        "--live",
        action="store_true",
        help="Visit https://example.com/ in the test profile instead of the loopback fixture",
    )
    args = cli.parse_args()
    for app in [bench.APP, bench.STOCK] if args.app == "both" else [args.app]:
        with bench.boot() as link:
            if args.live:
                example(link, app)
            else:
                check(link, app)


if __name__ == "__main__":
    main()
