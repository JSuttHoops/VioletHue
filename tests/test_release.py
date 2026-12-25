"""Regression tests for release contents and the offline relink path."""

import gzip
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
from full import check_store


def cpio_file(name, content=b"", mode=0o100755):
    path = name.encode() + b"\0"
    fields = [0, mode, 0, 0, 1, 0, len(content), 0, 0, 0, 0, len(path), 0]
    header = b"070701" + b"".join(b"%08x" % field for field in fields) + path
    return header + bytes(-len(header) % 4) + content + bytes(-len(content) % 4)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_store_release(self):
        check_store.check_bundle_size(512 << 20)
        for size in (0, (512 << 20) + 1):
            with self.assertRaises(ValueError):
                check_store.check_bundle_size(size)
        manifest = (release.APP / "manifest.txt").read_text(encoding="utf-8").strip()
        report = (
            f"chunked: 1 chunk; 0 bad\nentrypoint: bin/violethue\nmanifest: {manifest!r}\n"
            "libexec/ladybird-render\nlib/libviolet_webview.so\nlib/liblagom-web.so\n"
        )
        release.check_full_report(report)
        for before, after in (
            ("audio-out", "audio-in"),
            ("bin/violethue", "bin/violethue-old"),
            ("0 bad", "1 bad"),
            ("libexec/ladybird-render", ""),
        ):
            with self.subTest(before=before), self.assertRaises(ValueError):
                release.check_full_report(report.replace(before, after))

    def test_store_prerequisites_in_emulator_and_handset_images(self):
        path = self.root / "image"
        arm64 = b"\x7fELF\x02\x01" + bytes(12) + b"\xb7\x00" + bytes(44)
        store = cpio_file(
            check_store.STORE, arm64 + check_store.LOADER.encode() + b"\0"
        )
        loader = cpio_file(check_store.LOADER, arm64)
        end = cpio_file("TRAILER!!!")
        good = store + loader + end
        packed = gzip.compress(good)
        path.write_bytes(b"VOT1...VGZ1" + len(packed).to_bytes(4, "little") + packed)
        check_store.check_image(path)
        path.write_bytes(good)
        check_store.check_image(path)
        path.write_bytes(loader + end)
        check_store.check_image(path, require_store=False)
        with self.assertRaisesRegex(ValueError, "apps/store"):
            check_store.check_image(path)
        for bad in (
            store + end,  # Store mentions the path, but the loader is absent.
            good[:-5],
            b"bad",
            b"VOT1VGZ1" + bytes(4),
            store + cpio_file(check_store.LOADER, arm64, 0o100644) + end,
            store + loader.replace(b"\xb7\x00", b"\x3e\x00") + end,
            store + cpio_file(check_store.LOADER, arm64[:8]) + end,
        ):
            path.write_bytes(bad)
            with self.assertRaises(ValueError):
                check_store.check_image(path)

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
