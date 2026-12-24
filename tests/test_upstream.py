"""Keep the local engine attached to the reviewed browser sources."""

import re
import subprocess
import sys
import unittest
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT / "tools"))
import prepare


class Upstream(unittest.TestCase):
    def test_browser_and_parser_sources_match_their_pins(self):
        browser = prepare.SDK
        parser = browser / "build" / "ladybird"
        prepare.verify(browser, prepare.REVISION)
        prepare.verify(parser, prepare.PARSER)
        for checkout, paths in (
            (browser, ["apps/open/ladybird/src", "apps/lib/violet/src"]),
            (parser, ["AK/Rust", "Libraries/LibWeb/HTML/Parser/Rust"]),
        ):
            with self.subTest(checkout=checkout):
                result = subprocess.check_output(
                    [
                        "git",
                        "-C",
                        checkout,
                        "diff",
                        "--name-only",
                        "HEAD",
                        "--",
                        *paths,
                    ],
                    text=True,
                )
                self.assertEqual(result.strip(), "")

    def test_platform_modules_come_from_stock_and_have_licenses(self):
        engine = PROJECT / "engine"
        source = (engine / "lib.rs").read_text(encoding="utf-8")
        modules = re.findall(r'#\[path = "([^"]+)"\]\s+pub mod (\w+);', source)
        expected = {
            "ak_runtime",
            "image",
            "hydrate",
            "net",
            "url",
        }
        self.assertEqual({name for _, name in modules}, expected)
        # Reader shares a scope with our DOM selection adapter. The engine
        # test reader_body_matches_stock compares every line of code.
        self.assertIn('include!(concat!(env!("OUT_DIR"), "/reader.rs"))', source)
        build = (engine / "build.rs").read_text(encoding="utf-8")
        for name in ["dom", "style", "layout"]:
            self.assertIn(f'adapted("{name}")', build)
            self.assertIn(f'include!(concat!(env!("OUT_DIR"), "/{name}.rs"))', source)
        self.assertIn("../build/sdk/apps/open/ladybird/src/{name}.rs", build)
        self.assertIn('"../build/sdk/apps/open/ladybird/src/reader.rs"', build)
        for path, name in modules:
            stock = prepare.SDK / "apps" / "open" / "ladybird" / "src" / f"{name}.rs"
            self.assertTrue(stock.samefile(engine / path))
        for name, root in [
            ("VioletOS", prepare.SDK),
            ("Ladybird", prepare.SDK / "build" / "ladybird"),
        ]:
            notice = (engine / f"LICENSE-{name}").read_text(encoding="utf-8")
            self.assertEqual(notice, (root / "LICENSE").read_text(encoding="utf-8"))
