"""Collect Full's engine sources and notices from the pinned Linux build."""

import hashlib
import shutil
import struct
import subprocess
import tarfile
import tempfile
from pathlib import Path

import tomllib

ROOT = Path("/workspace")
BUILD = ROOT / "build"
SRC = ROOT / "upstream"
RESULT = Path("/result")
REVISION = "21702e463c62b3d82f1994be8726c43689713f33"


def font_credits(font):
    # Read the copyright and licensing records embedded in the installed font.
    data = font.read_bytes()
    count = struct.unpack_from(">H", data, 4)[0]
    for i in range(count):
        tag, _, offset, size = struct.unpack_from(">4sIII", data, 12 + i * 16)
        if tag == b"name":
            table = data[offset : offset + size]
            break
    else:
        raise ValueError(font)
    _, count, base = struct.unpack_from(">HHH", table)
    records = {}
    for i in range(count):
        platform, _, lang, key, length, start = struct.unpack_from(
            ">6H", table, 6 + 12 * i
        )
        if platform == 3 and lang == 0x409 and key in (0, 13, 14):
            records[key] = table[base + start : base + start + length].decode(
                "utf-16-be"
            )
    return "\n".join(records.values())


def collect(dest):
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=SRC, text=True
    ).strip()
    if revision != REVISION:
        raise ValueError(f"Unexpected engine {revision}")
    # Only committed source trees. All port and VioletHue patches are supplied
    # separately, so no local Git data or worktree debris enters the release.
    subprocess.run(
        [
            "git",
            "archive",
            "--format=tar.gz",
            f"--output={dest}/ladybird.tar.gz",
            revision,
            "AK",
            "Libraries",
            "Services",
            "Meta",
            "Base",
            "LICENSE",
            "Cargo.toml",
            "Cargo.lock",
            "vcpkg.json",
            "vcpkg-configuration.json",
            "CMakeLists.txt",
            "CMakePresets.json",
            "rust-toolchain.toml",
        ],
        cwd=SRC,
        check=True,
    )
    vcpkg = BUILD / "vcpkg"
    for name in (
        "ffmpeg-ffmpeg-n9.0.2.tar.gz",
        "libunistring-1.2.tar.xz",
        "libidn2-2.3.7.tar.gz",
        "dbus-dbus-dbus-1.16.4.tar.gz",
        "rockdaboot-libpsl-0.23.3.tar.gz",
    ):
        shutil.copyfile(vcpkg / "downloads" / name, dest / name)
    for dep in ("libidn2", "libunistring", "dbus"):
        ports = vcpkg / "buildtrees/versioning_/versions" / dep
        shutil.copytree(ports, dest / "ports" / dep)
    shutil.copyfile(BUILD / "musl-1.2.5.tar.gz", dest / "musl-1.2.5.tar.gz")
    config = vcpkg / "buildtrees/ffmpeg/arm64-linux-dynamic-rel/config.h"
    for flag in ("GPL", "NONFREE", "VERSION3"):
        if f"#define CONFIG_{flag} 0" not in config.read_text().splitlines():
            raise ValueError(f"Check FFmpeg {flag}")
    shutil.copyfile(config, dest / "ffmpeg-config.h")
    lock = tomllib.loads((SRC / "Cargo.lock").read_text())
    cache = BUILD / "cargo/registry/cache"
    crates = dest / "crates"
    crates.mkdir()
    for pkg in lock["package"]:
        if "checksum" not in pkg:
            continue
        name = f"{pkg['name']}-{pkg['version']}.crate"
        for crate in cache.glob(f"*/{name}"):
            if hashlib.sha256(crate.read_bytes()).hexdigest() != pkg["checksum"]:
                raise ValueError(name)
            shutil.copyfile(crate, crates / name)
            break
    if not list(crates.glob("adblock-*.crate")):
        raise ValueError("Missing adblock source")
    root = BUILD / "ladybird-release/vcpkg_installed/arm64-linux-dynamic/share"
    with (dest / "ENGINE-NOTICES.txt").open("w", encoding="utf-8") as out:
        print(f"Ladybird {revision}\n{(SRC / 'LICENSE').read_text()}", file=out)
        for path in sorted(root.glob("*/copyright")):
            print(
                f"\n=== {path.parent.name} ===\n{path.read_text(errors='replace')}",
                file=out,
            )
        for font in sorted((BUILD / "stage/share/Lagom/fonts").glob("*.ttf")):
            print(f"\n=== {font.name} ===\n{font_credits(font)}", file=out)
    shutil.copyfile(dest / "ENGINE-NOTICES.txt", RESULT / "ENGINE-NOTICES.txt")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        dest = Path(tmp)
        collect(dest)
        with tarfile.open(
            RESULT / "violethue-engine-source.tar.gz", "w:gz", compresslevel=1
        ) as archive:
            archive.add(dest, arcname="violethue-engine")
        print("Collected ARM64 engine dependencies and notices")


if __name__ == "__main__":
    main()
