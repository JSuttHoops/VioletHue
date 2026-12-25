"""Serve only deterministic test resources on loopback. No proxy or file browsing."""

import argparse
import re
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PAGE = b"""<!doctype html><html><head><title>Playback test</title></head>
<body><h1>Playback test</h1><video controls><source src="/motion.mp4"></video>
<p><a href="/motion.mp4">Direct MP4</a></p></body></html>"""


def handler(clip):
    class Fixture(BaseHTTPRequestHandler):
        def do_GET(self):
            path = self.path.split("?")[0]
            resources = {
                "/": ("text/html", PAGE),
                "/motion.mp4": ("video/mp4", clip),
            }
            if path not in resources:
                self.send_error(404)
                return
            mime, data = resources[path]
            size = len(data)
            m = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
            if m and path == "/motion.mp4":
                start, end = int(m[1]), min(int(m[2] or size), size - 1)
                if start > end:
                    self.send_error(416)
                    return
                data = data[start : end + 1]
                self.send_response(206)
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            else:
                self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    return Fixture


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("clip", type=Path)
    args = parser.parse_args()
    with ThreadingHTTPServer(
        ("127.0.0.1", 18922), handler(args.clip.read_bytes())
    ) as server:
        server.serve_forever()
