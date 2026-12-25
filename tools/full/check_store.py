"""Check Store and Full's loader in a local VioletOS initfs.cpio or Fogona .vota."""

import argparse
import stat
import zlib
from pathlib import Path

LOADER = "lib/ld-musl-aarch64.so.1"
STORE = "apps/store"
MAX_INITFS = 128 << 20


def check_bundle_size(size):
    # apps/open/store/src/github.rs accepts larger VBDLs than standalone ELFs.
    if not 0 < size <= 512 << 20:
        raise ValueError("Store needs a nonempty bundle of at most 512 MiB")


def initfs(image):
    """Read the VGZ1 ramdisk without unpacking any paths onto the host."""
    if image.startswith(b"070701"):
        return image
    if image.startswith(b"VOT1"):
        offset = image.find(b"VGZ1")
        while offset != -1:
            start = offset + 8
            size = int.from_bytes(image[offset + 4 : start], "little")
            if start + size <= len(image) and image[start : start + 2] == b"\x1f\x8b":
                gzip = zlib.decompressobj(16 + zlib.MAX_WBITS)
                data = gzip.decompress(image[start : start + size], MAX_INITFS + 1)
                if gzip.eof and len(data) <= MAX_INITFS and data.startswith(b"070701"):
                    return data
            offset = image.find(b"VGZ1", offset + 4)
    raise ValueError(
        "Expected a newc initfs.cpio or a Fogona update with a VGZ1 ramdisk"
    )


def check_image(path, *, require_store=True):
    """Check actual newc entries. A program can mention a path it doesn't ship."""
    with path.open("rb") as source:
        raw = source.read(MAX_INITFS + 1)
    if len(raw) > MAX_INITFS:
        raise ValueError("Image exceeds the 128 MiB inspection limit")
    data = initfs(raw)
    missing = {LOADER, STORE} if require_store else {LOADER}
    offset = 0
    while data[offset : offset + 6] == b"070701":
        header = data[offset : offset + 110]
        mode = int(header[14:22], 16)
        size = int(header[54:62], 16)
        length = int(header[94:102], 16)
        start = offset + 110
        end = start + length
        body = (end + 3) & ~3
        if length < 1 or body + size > len(data) or data[end - 1] != 0:
            raise ValueError("Invalid initfs entry")
        name = data[start : end - 1].decode()
        if name == "TRAILER!!!":
            if missing:
                raise ValueError("Missing " + ", ".join(sorted(missing)))
            return
        if name in missing:
            elf = data[body : body + min(size, 64)]
            if not (
                stat.S_ISREG(mode)
                and mode & 0o111
                and len(elf) == 64
                and elf.startswith(b"\x7fELF\x02\x01")
                and int.from_bytes(elf[18:20], "little") == 183  # EM_AARCH64
            ):
                raise ValueError(f"{name} is not an executable ARM64 ELF")
            missing.remove(name)
        offset = (body + size + 3) & ~3
    raise ValueError("Incomplete initfs archive")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    try:
        check_image(parser.parse_args().image)
    except (OSError, ValueError, zlib.error) as error:
        parser.exit(1, f"Store prerequisites not verified: {error}\n")
    print(f"Found ARM64 /{STORE} and /{LOADER}. Launch still needs a device test.")
