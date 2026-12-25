"""Keep unsupported filter syntax out of the native domain index."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import filter_lists as rules


class FilterLists(unittest.TestCase):
    def test_only_unqualified_domain_and_document_rules(self):
        sources = dict.fromkeys(rules.LISTS + rules.EXCEPTIONS, "")
        sources[rules.LISTS[0]] = """
||ads.test^
||page.test^$document
||third.test^$third-party
||popup.test^$popup
||narrow.test/path
||pattern*.test^
||127.0.0.1^
||except.test^
||shared.test^
||duplicate.test^
||duplicate.test^$document
"""
        sources[rules.LISTS[1]] = (
            "||metrics.test^\n||ads.test^\n||tracker.test^$document"
        )
        sources[rules.EXCEPTIONS[0]] = (
            "@@||except.test^$image\n@@||img.shared.test/icons"
        )
        self.assertEqual(
            rules.parse(sources),
            {
                "a": {"ads.test", "duplicate.test"},
                "d": {"page.test"},
                "t": {"metrics.test"},
            },
        )

    def test_data_matches_maintainer_pin(self):
        header = rules.OUT.read_text(encoding="utf-8").splitlines()[:4]
        self.assertIn(rules.REVISION, header[2])
        self.assertIn("CC BY-SA 3.0", header[0])
