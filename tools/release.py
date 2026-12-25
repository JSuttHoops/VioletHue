"""Build the ARM64 executable and matching LGPL materials locally. Never publish."""

import hashlib
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

import media
import notices
import prepare
from relink import STORE_LIMIT

APP = prepare.HERE
SDK = prepare.SDK
PARSER = SDK / "build/ladybird"
ARCHIVE = "ffmpeg.tar.xz"
SOURCE = "violethue-source.zip"
BINARY = "violethue-aarch64.elf"
NOTICE = "NOTICES.txt"


def copy_tracked(root, dest, paths):
    # No working profiles, tool caches or private Git metadata.
    files = (
        subprocess.check_output(["git", "ls-files", "-z", "--", *paths], cwd=root)
        .decode()
        .split("\0")
    )
    for name in filter(None, files):
        src = root / name
        if (
            not src.is_file()
            or src.is_symlink()
            or not src.resolve().is_relative_to(root)
        ):
            raise ValueError(f"Expected a regular source file: {name}")
        target = dest / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, target)


def verify_media(path):
    if hashlib.sha256(path.read_bytes()).hexdigest() != media.FILES[ARCHIVE][1]:
        raise ValueError("FFmpeg source differs from the pinned release")
    with tarfile.open(path, "r:xz") as tar:
        entry = next(m for m in tar if m.name.endswith("/COPYING.LGPLv2.1"))
        if (
            tar.extractfile(entry).read()
            != (APP / "engine/LICENSE-FFmpeg").read_bytes()
        ):
            raise ValueError("Review the FFmpeg license")


def write_notices(kit, texts):
    fonts = kit / "build/sdk/apps/lib/violet/fonts"
    for path in [
        kit / "LICENSE",
        kit / "CREDITS.md",
        *sorted((kit / "engine").glob("LICENSE-*")),
        kit / "fonts/LICENSE.md",
        fonts / "LICENSE",
        *sorted(fonts.rglob("*-OFL.txt")),
        fonts / "emoji/Unicode-LICENSE.txt",
    ]:
        texts.setdefault(path.read_text(encoding="utf-8").strip(), []).append(
            path.relative_to(kit).as_posix()
        )
    musl = APP / "build/toolchain/ziglang/lib/libc/musl/COPYRIGHT"
    texts.setdefault(musl.read_text(encoding="utf-8").strip(), []).append("musl")
    docs = (
        Path(
            subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        )
        / "share/doc/rust"
    )
    shutil.copyfile(docs / "COPYRIGHT-library.html", kit / "COPYRIGHT-library.html")
    shutil.copytree(docs / "licenses", kit / "licenses")
    with (kit / NOTICE).open("w", encoding="utf-8", newline="\n") as out:
        out.write(
            "VioletHue uses FFmpeg under LGPL 2.1 or later. See RELINK.md in violethue-source.zip.\n"
        )
        out.write(
            "Rust standard library notices are in COPYRIGHT-library.html in that archive.\n"
        )
        for body, names in texts.items():
            out.write("\n=== " + ", ".join(names) + " ===\n\n" + body + "\n")


def assemble(kit):
    prepare.verify(SDK, prepare.REVISION)
    prepare.verify(PARSER, prepare.PARSER)
    index, texts = notices.inventory()
    notices.check_index(index)
    source = media.OUT / ARCHIVE
    verify_media(source)
    copy_tracked(
        APP,
        kit,
        [
            ".cargo/config.toml",
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "manifest.txt",
            "app.txt",
            "engine",
            "host-sdk",
            "src",
            "pages",
            "fonts",
            "LICENSE",
            "CREDITS.md",
            "THIRD-PARTY.md",
            "RELINK.md",
            "tools/media.py",
            "tools/media.sh",
            "tools/prepare.py",
            "tools/notices.py",
            "tools/relink.py",
            "tools/ar.cmd",
            "tools/cc.cmd",
            "tools/cc.py",
            "tools/filter_lists.py",
            "tools/full/probe.rs",
        ],
    )
    sdk = kit / "build/sdk"
    copy_tracked(
        SDK,
        sdk,
        [
            "LICENSE",
            "apps/lib/violet",
            "apps/open/ladybird/src",
            "targets/moto-g-pure/credential.rs",
            "tools/elf_check.py",
            "tools/relro_seal.rs",
        ],
    )
    copy_tracked(
        PARSER,
        sdk / "build/ladybird",
        [
            "Cargo.toml",
            "LICENSE",
            "AK/Rust",
            "Libraries/LibWeb/HTML/Parser/Rust",
            "Libraries/LibWeb/HTML/Parser/Entities.json",
            "Libraries/LibWeb/HTML/TagNames.h",
            "Libraries/LibWeb/HTML/AttributeNames.h",
            "Libraries/LibWeb/SVG/TagNames.h",
            "Libraries/LibWeb/MathML/TagNames.h",
        ],
    )
    (kit / "build/media").mkdir()
    shutil.copyfile(source, kit / "build/media" / ARCHIVE)
    (kit / "UPSTREAM.txt").write_text(
        f"VioletOS {prepare.REVISION}\nLadybird {prepare.PARSER}\n"
        f"{media.FILES[ARCHIVE][0]} {media.FILES[ARCHIVE][1]}\n",
        encoding="utf-8",
    )
    write_notices(kit, texts)
    subprocess.run(
        [
            "cargo",
            "vendor",
            "--quiet",
            "--locked",
            "--offline",
            "--versioned-dirs",
            "vendor",
        ],
        cwd=kit,
        check=True,
    )
    with (kit / ".cargo/config.toml").open("a", encoding="utf-8") as f:
        f.write(
            '\n[source.crates-io]\nreplace-with = "local"\n[source.local]\ndirectory = "vendor"\n'
        )
    # cbindgen separately queries Ladybird's workspace. Resolve its metadata
    # against the vendored versions that actually compile into VioletHue.
    subprocess.run(
        ["cargo", "generate-lockfile", "--offline"],
        cwd=sdk / "build/ladybird",
        check=True,
    )


def archive_source(kit, output):
    # Some vendored crates use the Unix epoch, earlier than ZIP permits.
    with zipfile.ZipFile(
        output, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False
    ) as archive:
        for path in sorted(kit.rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(kit))


def main():
    dest = APP / "build/release"
    with (
        tempfile.TemporaryDirectory(dir=APP / "build") as tmp,
        tempfile.TemporaryDirectory(prefix="hue-") as work,
    ):
        stage = Path(tmp)
        kit = Path(work)
        assemble(kit)
        archive_source(kit, stage / SOURCE)
        # Keep the build tools out of the archive. Use the prepared Zig installs.
        shutil.copyfile(media.OUT / "zig.whl", kit / "build/media/zig.whl")
        env = dict(
            os.environ,
            CARGO_NET_OFFLINE="true",
            CC_aarch64_unknown_linux_musl=str(APP / "tools/cc.cmd"),
            AR_aarch64_unknown_linux_musl=str(APP / "tools/ar.cmd"),
        )
        subprocess.run(
            [sys.executable, "tools/relink.py"], cwd=kit, env=env, check=True
        )
        exe = kit / "build" / BINARY
        if exe.stat().st_size > STORE_LIMIT:
            raise ValueError("Executable exceeds the Store limit")
        if os.fsencode(kit) in exe.read_bytes():
            raise ValueError("Build directory leaked into executable")
        shutil.copyfile(exe, stage / BINARY)
        shutil.copyfile(kit / NOTICE, stage / NOTICE)
        outputs = [BINARY, SOURCE, NOTICE]
        with (stage / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as checks:
            for name in outputs:
                with (stage / name).open("rb") as stream:
                    checks.write(
                        f"{hashlib.file_digest(stream, 'sha256').hexdigest()}  {name}\n"
                    )
        dest.mkdir(exist_ok=True)
        for name in outputs + ["SHA256SUMS"]:
            os.replace(stage / name, dest / name)
    print(f"Local release files ready in {dest}")


if __name__ == "__main__":
    main()
