"""Regression tests for release contents and the offline relink path."""

import hashlib
import io
import os
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import notices
import release
import relink


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_capabilities_survive_relink(self):
        text = (release.APP / "manifest.txt").read_text(encoding="ascii")
        data = text.strip().encode("ascii") + b"\n"
        trailer = data + len(data).to_bytes(2, "little") + b"VMF1"
        self.assertEqual(
            relink.installable(b"elf", text.replace("\n", "\r\n")), b"elf" + trailer
        )
        for invalid in ["", "missing", "caps: " + "x" * 65536]:
            with self.assertRaises(ValueError):
                relink.installable(b"elf", invalid)

    def test_archive_preserves_old_crate_and_cargo_configuration(self):
        kit = self.root / "kit"
        (kit / ".cargo").mkdir(parents=True)
        cfg = kit / ".cargo/config.toml"
        cfg.write_bytes(b"directory = 'vendor'\n")
        os.utime(cfg, (1, 1))
        release.archive_source(kit, self.root / "test.zip")
        with zipfile.ZipFile(self.root / "test.zip") as archive:
            self.assertEqual(archive.namelist(), [".cargo/config.toml"])
            self.assertEqual(archive.read(".cargo/config.toml"), cfg.read_bytes())

    def test_reject_wrong_source_or_license(self):
        src = self.root / "test.tar.xz"
        correct = (release.APP / "engine/LICENSE-FFmpeg").read_bytes()
        for license_text in [correct, b"different terms"]:
            with tarfile.open(src, "w:xz") as archive:
                member = tarfile.TarInfo("ffmpeg/COPYING.LGPLv2.1")
                member.size = len(license_text)
                archive.addfile(member, io.BytesIO(license_text))
            with self.assertRaisesRegex(ValueError, "pinned release"):
                release.verify_media(src)
            digest = hashlib.sha256(src.read_bytes()).hexdigest()
            with patch.dict(release.media.FILES, {release.ARCHIVE: ("test", digest)}):
                if license_text == correct:
                    release.verify_media(src)
                else:
                    with self.assertRaisesRegex(ValueError, "license"):
                        release.verify_media(src)

    def test_license_index_drift_and_nested_notices(self):
        nested = self.root / "third_party"
        nested.mkdir()
        for path in [
            self.root / "LICENSE-MIT",
            nested / "LICENSE",
            nested / "AUTHORS",
            self.root / "code.rs",
        ]:
            path.write_text("test", encoding="ascii")
        self.assertCountEqual(
            [n.name for n in notices.registry_notices(self.root)],
            ["LICENSE-MIT", "LICENSE", "AUTHORS"],
        )
        with patch.object(notices, "INDEX", self.root / "LICENSE-MIT"):
            notices.check_index("test")
            with self.assertRaisesRegex(ValueError, "license changes"):
                notices.check_index("different")

    def test_source_copy_excludes_untracked_files(self):
        (self.root / "source.rs").write_bytes(b"source")
        (self.root / "local.env").write_bytes(b"private")
        target = self.root / "kit"
        with patch.object(
            release.subprocess, "check_output", return_value=b"source.rs\0"
        ):
            release.copy_tracked(self.root, target, ["."])
        self.assertEqual([p.name for p in target.iterdir()], ["source.rs"])
        with (
            patch.object(
                release.subprocess, "check_output", return_value=b"../absent\0"
            ),
            self.assertRaises(ValueError),
        ):
            release.copy_tracked(self.root, target, ["."])
