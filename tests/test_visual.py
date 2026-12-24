"""Guard the visual checks against false passes without needing a browser."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import visual


class VisualChecks(unittest.TestCase):
    def test_detects_overlap_gaps_overflow_missing_pixels_and_markers(self):
        example = {
            "text": [
                (10, 10, 40, 28, "A"),
                (20, 15, 65, 35, "B"),
                (10, 140, 745, 155, "C"),
            ],
            "image_boxes": [(0, 100, 64, 155)],
            "images": 1,
            "decoded": 0,
            "bullets": 2,
        }
        expected = {"images": 1, "bullets": 1, "max_gap": 60}
        example.update(visual.measure(example, expected))
        self.assertEqual(example["overlaps"], 2)
        self.assertEqual(example["overflow"], 25)
        self.assertEqual(example["extra_markers"], 1)
        self.assertEqual(example["missing_images"], 1)
        self.assertEqual(example["max_gap"], 105)
        self.assertTrue(visual.check(example, expected))

    def test_alignment_and_visibility_are_checked_even_without_overlap(self):
        expected = {
            "images": 0,
            "bullets": 0,
            "max_gap": 50,
            "rows": [["A", "B"]],
            "visible": ["A", "B"],
        }
        data = {
            "text": [(0, 10, 30, 20, "A"), (32, 10, 50, 20, "B")],
            "images": 0,
            "bullets": 0,
            "decoded": 0,
        }
        data.update(visual.measure(data, expected))
        self.assertFalse(visual.check(data, expected))
        data["text"][1] = (32, 1400, 50, 1420, "B")
        self.assertTrue(visual.check(data, expected))
