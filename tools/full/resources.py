"""Put PDF.js's CSS-only SVGs directly in the packaged stylesheet.

Each distinct file in a chunked Violet bundle consumes at least 64 KiB.
Embedding the small toolbar icons leaves room for two copies of VioletHue in
QEMU's 512 MiB app area during an update. Keep the entire engine and its
helpers. Never edit the original resources or change the viewer policy.
"""

import argparse
import base64
import re
import shutil
from pathlib import Path

VIEWER = Path("ladybird/pdfjs/web")
ICON = re.compile(rb"url\(images/([a-zA-Z0-9_-]+\.svg)\)")


def prepare(source: Path, output: Path):
    web = source / VIEWER
    body = (web / "viewer.html").read_bytes()
    css = (web / "viewer.css").read_bytes()
    other = body + (web / "viewer.mjs").read_bytes()
    if not re.search(rb"img-src [^;]*\bdata:", body):
        raise ValueError("Check the PDF viewer image policy before embedding icons")
    replaced = {}

    def embed(match):
        name = match[1]
        # Annotation artwork is looked up by a dynamically built filename.
        if name.startswith(b"annotation-") or name in other:
            return match[0]
        filename = name.decode("ascii")
        path = web / "images" / filename
        replaced[filename] = base64.b64encode(path.read_bytes())
        return b'url("data:image/svg+xml;base64,' + replaced[filename] + b'")'

    packed = ICON.sub(embed, css)
    for filename in replaced:
        if filename.encode("ascii") in packed:
            raise ValueError(f"Unresolved CSS reference to {filename}")

    def skip(folder, _names):
        # Only port resources belong here. Never include another client's
        # pages from a reused engine build.
        if Path(folder) == source:
            return set(_names) - {"fonts", "icons", "ladybird", "ssl", "themes"}
        return set(replaced) if Path(folder) == web / "images" else set()

    shutil.copytree(source, output, ignore=skip)
    (output / VIEWER / "viewer.css").write_bytes(packed)
    return len(replaced)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    print("Embedded PDF toolbar images:", prepare(args.source, args.output))
