"""Exercise the timing and permission guards without a running emulator."""

import http.client
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import compare as bench


class Timings(unittest.TestCase):
    def test_article_requires_both_page_and_text(self):
        frame = Image.new("RGB", (720, 1600), bench.PAPER)
        self.assertFalse(bench.is_article(frame))
        frame.paste(bench.INK, (40, 230, 51, 241))
        self.assertTrue(bench.is_article(frame))
        self.assertFalse(bench.is_article(frame, bench.SECOND_PAPER))
        frame.putpixel((200, 890), (0, 0, 0))
        self.assertFalse(bench.is_article(frame))

    def test_link_requires_visible_text_inside_the_content(self):
        frame = Image.new("RGB", (720, 1600), bench.PAPER)
        brush = ImageDraw.Draw(frame)
        brush.rectangle([100, 1400, 450, 1500], fill="blue")
        brush.point((13, 225), fill="blue")
        with self.assertRaisesRegex(RuntimeError, "link"):
            bench.next_link(frame)
        brush.point((13, 225), fill=bench.PAPER)
        brush.rectangle([180, 400, 279, 439], fill="blue")
        self.assertEqual(bench.next_link(frame), (230, 420))

    def test_medians_measure_seconds_separately_per_browser(self):
        observations = [
            {"app": bench.APP, "launch_s": seconds, "page_kib": 123}
            for seconds in (1.2, 100, 1.0, 1.4)
        ]
        observations.append({"app": bench.STOCK, "launch_s": 1.9})
        self.assertEqual(bench.medians(observations, bench.APP), {"launch_s": 1.3})
        self.assertEqual(bench.medians(observations, bench.STOCK), {"launch_s": 1.9})

    def test_median_uses_decimal_milliseconds_for_even_samples(self):
        rows = [{"app": bench.APP, "time_s": n} for n in (0.928, 0.929)]
        self.assertEqual(bench.medians(rows, bench.APP), {"time_s": 0.929})

    def test_route_gets_real_responses_and_restores_mapping(self):
        relay = SimpleNamespace(hosts={"other": "unchanged"})
        initial = relay.hosts
        with bench.article(relay) as hits:
            http = http_client(relay)
            for index, (url, expected) in enumerate(
                [("/", bench.HTML), ("/two", bench.SECOND_HTML)]
            ):
                http.request("GET", url)
                response = http.getresponse()
                self.assertEqual(response.status, 200)
                self.assertEqual(response.getheader("Cache-Control"), "no-store")
                self.assertEqual(response.read(), expected)
                self.assertEqual(len(hits), index + 1)
            http.close()
        self.assertIs(relay.hosts, initial)

    def test_return_from_home_expects_one_article_reload_before_the_link(self):
        relay = SimpleNamespace(hosts={})
        with bench.article(relay, reload_on_return=True) as hits:
            http = http_client(relay)
            for path in ("/", "/", "/two"):
                http.request("GET", path)
                response = http.getresponse()
                self.assertEqual(response.status, 200)
                response.read()
            http.close()
            self.assertEqual(len(hits), 3)

    def test_unexpected_request_fails_the_measurement(self):
        relay = SimpleNamespace(hosts={})
        with (
            self.assertRaisesRegex(RuntimeError, "Unexpected requests"),
            bench.article(relay) as hits,
        ):
            http = http_client(relay)
            http.request("GET", "/two")
            response = http.getresponse()
            self.assertEqual(response.status, 404)
            response.read()
            http.close()
            self.assertFalse(hits)
        self.assertEqual(relay.hosts, {})


def http_client(relay):
    return http.client.HTTPConnection(relay.hosts[bench.TARGET], timeout=3)


class PermissionGuard(unittest.TestCase):
    def setUp(self):
        self.im = Image.new("RGB", (720, 1600), (209, 176, 254))
        self.link = Mock()
        self.link.guest.frame.return_value = (1, self.im)
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.enterContext(patch.object(bench, "RESULTS", Path(temp.name)))
        self.enterContext(patch.object(bench, "PROMPT", bench.permission(self.im)))
        self.enterContext(patch.object(bench.time, "sleep"))

    def test_only_setup_for_the_expected_app_can_touch_permission(self):
        for app, setup in [(bench.STOCK, True), (bench.APP, False)]:
            with self.assertRaisesRegex(RuntimeError, "permission pending"):
                bench.check_prompt(self.link, app, setup)(self.im)
        self.link.gesture.assert_not_called()

    def test_even_a_single_changed_pixel_blocks_approval(self):
        self.im.putpixel((315, 727), (255, 0, 0))
        with self.assertRaisesRegex(RuntimeError, "permission pending"):
            bench.check_prompt(self.link, bench.APP, True)(self.im)
        self.link.gesture.assert_not_called()

    def test_late_frame_must_still_match_and_no_duplicate_tap(self):
        observe = bench.check_prompt(self.link, bench.APP, True)
        altered = self.im.copy()
        altered.putpixel((319, 740), (0, 0, 0))
        self.link.guest.frame.return_value = (2, altered)
        with self.assertRaisesRegex(RuntimeError, "changed"):
            observe(self.im)
        self.link.gesture.assert_not_called()
        self.link.guest.frame.return_value = (3, self.im)
        observe(self.im)
        observe(self.im)
        self.link.gesture.assert_called_once_with(510, 966)
