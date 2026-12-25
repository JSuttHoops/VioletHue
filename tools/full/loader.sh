#!/usr/bin/env bash
# Build VioletOS's loader, including its 64 KiB mapping and stack-probe changes.
set -euo pipefail
work=$(mktemp -d)
cd "$work"
export PYTHONPATH=/violetos/tools
python3 - <<'PY'
import hashlib
from pathlib import Path
import subprocess
import tarfile

from build_python import MUSL
from build_initfs import loader_source

name, url, digest = MUSL
archive = Path("/workspace/build") / f"{name}.tar.gz"
sources = (
    url,
    "https://sources.buildroot.net/musl/" + archive.name,
    "https://distfiles.alpinelinux.org/distfiles/v3.20/" + archive.name,
)
if not archive.is_file() or hashlib.sha256(archive.read_bytes()).hexdigest() != digest:
    tmp = archive.with_suffix(".partial")
    for source in sources:
        result = subprocess.run(["curl", "--proto", "=https", "--connect-timeout", "10",
                                 "--max-time", "90", "-fsSL", source, "-o", tmp])
        if result.returncode == 0 and hashlib.sha256(tmp.read_bytes()).hexdigest() == digest:
            tmp.replace(archive)
            break
    else:
        raise SystemExit("Cannot obtain the musl archive pinned by VioletOS")
with tarfile.open(archive) as tar:
    tar.extractall(filter="data")
loader_source(Path(name), Path("src"))
PY
cd src
CC="gcc -mcpu=cortex-a53 -mno-outline-atomics" ./configure --disable-static --prefix=/ > /dev/null
make -j"${JOBS:-8}" lib/libc.so > /dev/null
strip --strip-unneeded -o /result/ld-musl-aarch64.so.1 lib/libc.so
readelf -h /result/ld-musl-aarch64.so.1 | grep AArch64
