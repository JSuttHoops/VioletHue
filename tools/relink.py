"""Build the ARM64 static PIE from the source kit without the Violet CLI."""

import argparse
import os
import struct
import subprocess
import sys
from pathlib import Path

import media

ROOT = Path(__file__).resolve().parents[1]
SDK_TOOLS = ROOT / "build/sdk/tools"
TARGET = "aarch64-unknown-linux-musl"
STORE_LIMIT = 8 * 1024 * 1024


def installable(elf, manifest):
    # Violet's VMF1 trailer carries the capabilities requested at install.
    data = manifest.replace("\r\n", "\n").strip().encode("ascii") + b"\n"
    if not data.startswith(b"caps:") or len(data) > 65535:
        raise ValueError("Invalid manifest.txt")
    return elf + data + struct.pack("<H", len(data)) + b"VMF1"


def link():
    sys.path.insert(0, str(SDK_TOOLS))
    import elf_check

    crt = (
        Path(
            subprocess.check_output(
                ["rustc", "--print", "target-libdir", "--target", TARGET], text=True
            ).strip()
        )
        / "self-contained"
    )
    seal = ROOT / "build/relro.o"
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "--crate-type=lib",
            "--emit=obj",
            "-Copt-level=2",
            "-Cpanic=abort",
            "-Crelocation-model=pic",
            "-Ccodegen-units=1",
            "--target",
            TARGET,
            SDK_TOOLS / "relro_seal.rs",
            "-o",
            seal,
        ],
        cwd=ROOT,
        check=True,
    )
    args = [
        "-pie",
        "--no-dynamic-linker",
        "-static",
        "-z",
        "text",
        "-z",
        "relro",
        crt / "rcrt1.o",
        crt / "crti.o",
        crt / "crtbeginS.o",
        f"-L{crt}",
        seal,
        crt / "crtendS.o",
        crt / "crtn.o",
    ]
    subprocess.run(
        [
            "cargo",
            "rustc",
            "--frozen",
            "--release",
            "--target",
            TARGET,
            "--target-dir",
            "build/relink",
            "--bin",
            "violethue",
            "--",
            "-Ctarget-cpu=cortex-a53",
            "-Crelocation-model=pic",
            "-Clink-self-contained=no",
            *[f"-Clink-arg={a}" for a in args],
        ],
        cwd=ROOT,
        check=True,
        env=dict(
            os.environ,
            CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="rust-lld",
            # Panic locations in dependencies otherwise reveal the builder's home.
            CARGO_ENCODED_RUSTFLAGS=f"--remap-path-prefix={ROOT}=violethue",
        ),
    )
    elf = (ROOT / "build/relink" / TARGET / "release/violethue").read_bytes()
    if not elf_check.inspect(elf, "aarch64"):
        raise ValueError("Invalid ARM64 ELF")
    elf_check.check({"violethue": elf}, arch="aarch64")
    return installable(elf, (ROOT / "manifest.txt").read_text(encoding="ascii"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ffmpeg", type=Path, help="Your modified FFmpeg .tar.xz")
    options = parser.parse_args()
    media.build(options.ffmpeg)
    binary = link()
    output = ROOT / "build/violethue-aarch64.elf"
    output.write_bytes(binary)
    print(f"Built {output} ({len(binary):,} bytes)")
    if len(binary) > STORE_LIMIT:
        print("This build exceeds the Store's 8 MiB standalone ELF limit.")


if __name__ == "__main__":
    main()
